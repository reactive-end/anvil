//! Strategy dispatcher and O(1) lookup helpers for resolving AST edges into `NodeId`s.

pub mod angular;
pub mod css;
pub mod dart;
pub mod godot;
pub mod http_routes;
pub mod infra;
pub mod kotlin;
pub mod nestjs;
mod path;
pub mod php;
pub mod python;
pub mod python_modules;
pub mod rust;
pub(crate) mod rust_cargo;
pub mod tsconfig;

pub use path::{join_normalized, normalize_join_rel};

use std::path::Path;

use anvil_core::traits::{EdgeKind, EdgeRef, Language};
use rustc_hash::FxHashMap;

use crate::model::{CodeGraph, GraphEdgeKind, NodeId};

/// Repository-level resolver metadata loaded from `tsconfig.json`, `pubspec.yaml`, Gradle, Cargo, and Composer.
#[derive(Debug, Clone, Default)]
pub struct ResolutionContext {
    pub tsconfig: tsconfig::TsConfigScopes,
    pub dart_packages: FxHashMap<String, String>,
    pub gradle_subprojects: FxHashMap<String, String>,
    pub rust_crates: FxHashMap<String, String>,
    pub php_psr4: Vec<php::Psr4Mapping>,
    pub godot: godot::GodotProjectContext,
    pub python_modules: python_modules::PythonModules,
    pub infra: infra::InfraIndex,
    /// TypeScript/JavaScript file -> the files it re-exports (`export * from`, `export { a } from`,
    /// or `export { a }` of an imported `a`), filled by [`ResolutionContext::index_reexports`].
    pub reexports: FxHashMap<String, Vec<String>>,
}

impl ResolutionContext {
    /// Loads language/framework resolution configs from `repo_root`, with the `tsconfig` scopes
    /// the repository-relative `files` about to be resolved need, and the Python modules of
    /// `graph`.
    pub fn load<'a>(
        repo_root: &Path,
        files: impl IntoIterator<Item = &'a str>,
        graph: &CodeGraph,
    ) -> Self {
        Self {
            tsconfig: tsconfig::TsConfigScopes::load(repo_root, files),
            dart_packages: dart::load_dart_packages(repo_root),
            gradle_subprojects: kotlin::load_gradle_subprojects(repo_root),
            rust_crates: rust::load_rust_crates(repo_root),
            php_psr4: php::load_php_psr4(repo_root),
            godot: godot::GodotProjectContext::load(repo_root),
            python_modules: python_modules::PythonModules::from_graph(graph),
            infra: infra::InfraIndex::from_graph(graph),
            reexports: FxHashMap::default(),
        }
    }

    /// Records which files each TypeScript/JavaScript file re-exports: those the graph already
    /// links (files resolved earlier) and those the `pending` files about to be resolved name.
    pub fn index_reexports(&mut self, graph: &CodeGraph, pending: &[(Language, Vec<EdgeRef>)]) {
        let mut reexports: FxHashMap<String, Vec<String>> = FxHashMap::default();
        let mut record = |from: &str, to: String| {
            let targets = reexports.entry(from.to_owned()).or_default();
            if !targets.contains(&to) {
                targets.push(to);
            }
        };
        for edge in &graph.edges {
            if edge.kind != GraphEdgeKind::ReExports || edge.is_tombstone() || !edge.is_resolved() {
                continue;
            }
            if let (Some(from), Some(to)) =
                (graph.get_node(edge.source), graph.get_node(edge.target))
                && !from.file.is_empty()
                && !to.file.is_empty()
            {
                record(&from.file, to.file.clone());
            }
        }
        for (language, edges) in pending {
            if !is_ts_family(*language) {
                continue;
            }
            for edge in edges.iter().filter(|e| e.kind == EdgeKind::ReExports) {
                let rules = self.tsconfig.rules_for(&edge.source_file);
                if let Some(to) = tsconfig::resolve_module_specifier(
                    &edge.source_file,
                    &edge.target_path_or_symbol,
                    graph,
                    rules,
                ) {
                    record(&edge.source_file, to);
                }
            }
        }
        self.reexports = reexports;
    }
}

fn is_ts_family(language: Language) -> bool {
    matches!(language, Language::TypeScript | Language::Tsx | Language::JavaScript | Language::Jsx)
}

/// Adds to `file_imports` the files they re-export, up to three levels: a function imported
/// from a module that re-exports it is defined in one of those files.
fn add_reexported_files(
    file_imports: &mut Vec<String>,
    reexports: &FxHashMap<String, Vec<String>>,
) {
    let mut start = 0;
    for _ in 0..3 {
        let end = file_imports.len();
        for i in start..end {
            let Some(targets) = reexports.get(&file_imports[i]) else {
                continue;
            };
            for target in targets {
                if !file_imports.contains(target) {
                    file_imports.push(target.clone());
                }
            }
        }
        if file_imports.len() == end {
            return;
        }
        start = end;
    }
}

/// Intermediate resolved or kept-external edge produced in parallel before `CodeGraph` insertion.
pub struct ResolvedEdge {
    pub source: NodeId,
    pub target: EdgeTarget,
    pub kind: GraphEdgeKind,
    pub line: u32,
}

/// Target of a `ResolvedEdge`: an internal `NodeId` or a non-noisy external string.
pub enum EdgeTarget {
    Node(NodeId),
    External(String),
}

/// Resolves a batch of `EdgeRef`s for a single file using two-pass import-aware matching.
pub fn resolve_file_edges(
    language: Language,
    raw_edges: &[EdgeRef],
    graph: &CodeGraph,
    ctx: &ResolutionContext,
) -> Vec<ResolvedEdge> {
    let mut file_imports: Vec<String> = Vec::new();
    let mut resolved_edges = Vec::with_capacity(raw_edges.len());

    let mut pass1_targets: Vec<Vec<NodeId>> = Vec::with_capacity(raw_edges.len());
    for edge in raw_edges {
        let targets = if is_pass1_edge(edge.kind) {
            resolve_import_targets(edge, language, graph, ctx)
        } else {
            Vec::new()
        };
        for &tid in &targets {
            if let Some(node) = graph.get_node(tid)
                && !node.file.is_empty()
                && !file_imports.contains(&node.file)
            {
                file_imports.push(node.file.clone());
            }
        }
        pass1_targets.push(targets);
    }
    if is_ts_family(language) {
        add_reexported_files(&mut file_imports, &ctx.reexports);
    }

    for (edge, pass1) in raw_edges.iter().zip(pass1_targets) {
        if edge.kind == EdgeKind::ExposesRoute {
            continue;
        }
        let Some(source) = resolve_source_node_id(edge, graph) else {
            continue;
        };
        if edge.kind == EdgeKind::CallsRoute {
            push_route_call_edges(edge, source, graph, &mut resolved_edges);
            continue;
        }
        let targets = if pass1.is_empty() {
            resolve_single_edge(edge, language, &file_imports, graph, ctx).into_iter().collect()
        } else {
            pass1
        };
        push_resolved(edge, source, targets, &mut resolved_edges);
    }
    resolved_edges
}

/// Import targets of `edge`: usually one file, every file of the package for a fan-out import
/// such as Kotlin's `import pkg.*`.
fn resolve_import_targets(
    edge: &EdgeRef,
    language: Language,
    graph: &CodeGraph,
    ctx: &ResolutionContext,
) -> Vec<NodeId> {
    let fan_out = match language {
        Language::Kotlin => kotlin::wildcard_import_files(edge, graph),
        Language::Terraform | Language::Shell => infra::resolve_infra_edge(edge, graph, &ctx.infra),
        _ => Vec::new(),
    };
    if !fan_out.is_empty() {
        return fan_out;
    }
    resolve_single_edge(edge, language, &[], graph, ctx).into_iter().collect()
}

/// One edge per resolved target; an unresolved edge is kept as external when it says something.
fn push_resolved(
    edge: &EdgeRef,
    source: NodeId,
    targets: Vec<NodeId>,
    out: &mut Vec<ResolvedEdge>,
) {
    let kind = GraphEdgeKind::from(edge.kind);
    if targets.is_empty() {
        if should_keep_unresolved(edge) {
            let target = EdgeTarget::External(edge.target_path_or_symbol.clone());
            out.push(ResolvedEdge { source, target, kind, line: edge.line });
        }
        return;
    }
    for tid in targets {
        out.push(ResolvedEdge { source, target: EdgeTarget::Node(tid), kind, line: edge.line });
    }
}

fn push_route_call_edges(
    edge: &EdgeRef,
    source: NodeId,
    graph: &CodeGraph,
    out: &mut Vec<ResolvedEdge>,
) {
    let targets = http_routes::resolve_calls_route_targets(&edge.target_path_or_symbol, graph);
    if targets.is_empty() {
        out.push(ResolvedEdge {
            source,
            target: EdgeTarget::External(edge.target_path_or_symbol.clone()),
            kind: GraphEdgeKind::CallsRoute,
            line: edge.line,
        });
        return;
    }
    for tid in targets {
        out.push(ResolvedEdge {
            source,
            target: EdgeTarget::Node(tid),
            kind: GraphEdgeKind::CallsRoute,
            line: edge.line,
        });
    }
}

fn should_keep_unresolved(edge: &EdgeRef) -> bool {
    match edge.kind {
        EdgeKind::Imports
        | EdgeKind::ReExports
        | EdgeKind::RendersTemplate
        | EdgeKind::Extends
        | EdgeKind::Implements
        | EdgeKind::Provides
        | EdgeKind::Injects
        | EdgeKind::CallsRoute => true,
        EdgeKind::Calls => {
            let t = edge.target_path_or_symbol.trim();
            !t.is_empty()
                && !t.contains('.')
                && !t.contains("::")
                && t.starts_with(|c: char| c.is_ascii_uppercase())
        }
        EdgeKind::UsesProp | EdgeKind::ExposesRoute => false,
    }
}

fn is_pass1_edge(kind: EdgeKind) -> bool {
    matches!(kind, EdgeKind::Imports | EdgeKind::ReExports | EdgeKind::RendersTemplate)
}

fn resolve_source_node_id(edge: &EdgeRef, graph: &CodeGraph) -> Option<NodeId> {
    if let Some(sym) = &edge.source_symbol {
        let sym_id = CodeGraph::symbol_node_id(&edge.source_file, sym);
        if let Some((nid, _)) = graph.node_by_id(&sym_id) {
            return Some(nid);
        }
    }
    let fid = CodeGraph::file_node_id(&edge.source_file);
    graph.node_by_id(&fid).map(|(nid, _)| nid)
}

/// Resolves a single `EdgeRef` using the language-appropriate strategy stack.
pub fn resolve_single_edge(
    edge: &EdgeRef,
    language: Language,
    file_imports: &[String],
    graph: &CodeGraph,
    ctx: &ResolutionContext,
) -> Option<NodeId> {
    match language {
        Language::TypeScript | Language::Tsx | Language::JavaScript | Language::Jsx => {
            let rules = ctx.tsconfig.rules_for(&edge.source_file);
            tsconfig::resolve_ts_edge(edge, file_imports, graph, rules)
                .or_else(|| angular::resolve_angular_edge(edge, file_imports, graph))
                .or_else(|| nestjs::resolve_nestjs_edge(edge, file_imports, graph))
        }
        Language::Html => angular::resolve_angular_edge(edge, file_imports, graph),
        Language::Css | Language::Scss => css::resolve_css_import(edge, graph),
        Language::Python => {
            python::resolve_python_edge(edge, file_imports, graph, &ctx.python_modules)
        }
        Language::Kotlin => {
            kotlin::resolve_kotlin_edge(edge, file_imports, graph, &ctx.gradle_subprojects)
        }
        Language::Dart => dart::resolve_dart_edge(edge, file_imports, graph, &ctx.dart_packages),
        Language::Rust => rust::resolve_rust_edge(edge, file_imports, graph, &ctx.rust_crates),
        Language::Php => php::resolve_php_edge(edge, file_imports, graph, &ctx.php_psr4),
        Language::Blade => php::resolve_blade_edge(edge, graph, &ctx.php_psr4),
        Language::GdScript | Language::GodotScene => {
            godot::resolve_godot_edge(edge, graph, &ctx.godot)
        }
        Language::Terraform | Language::Shell => {
            infra::resolve_infra_edge(edge, graph, &ctx.infra).into_iter().next()
        }
        _ => None,
    }
}

/// Picks the best symbol `NodeId` matching `name`, prioritizing `file_imports` and `source_file`.
pub fn pick_preferred_symbol(
    name: &str,
    source_file: &str,
    file_imports: &[String],
    graph: &CodeGraph,
) -> Option<NodeId> {
    if name.is_empty() {
        return None;
    }
    let candidates = graph.symbol_index.get(name)?;

    for &nid in candidates {
        if let Some(node) = graph.get_node(nid)
            && node.label == name
            && file_imports.iter().any(|imp| imp == &node.file)
        {
            return Some(nid);
        }
    }
    for &nid in candidates {
        if let Some(node) = graph.get_node(nid)
            && node.label == name
            && node.file == source_file
        {
            return Some(nid);
        }
    }
    None
}

/// Picks the symbol matching `name` whose node ID ends with `id_suffix` (e.g. `::name` for a
/// top-level symbol or `::Owner.member` for a typed member), prioritizing `preferred_files` then
/// `source_file`.
pub(crate) fn pick_symbol_with_suffix(
    name: &str,
    id_suffix: &str,
    source_file: &str,
    preferred_files: &[String],
    graph: &CodeGraph,
) -> Option<NodeId> {
    let ids = graph.symbol_index.get(name)?;
    let find_in = |predicate: &dyn Fn(&str) -> bool| {
        ids.iter().copied().find(|&nid| {
            graph
                .get_node(nid)
                .is_some_and(|n| n.label == name && n.id.ends_with(id_suffix) && predicate(&n.file))
        })
    };
    find_in(&|file| preferred_files.iter().any(|imp| imp == file))
        .or_else(|| find_in(&|file| file == source_file))
}
