//! Which definition a Rust call or type name means: by the path in front of it, the file's imports,
//! and what those re-export or, through `use super::*`, what the parent module imports.

use anvil_core::traits::{EdgeKind, EdgeRef};

use super::reexports::add_reexported_files;
use super::rust::resolve_rust_path;
use super::{ResolutionContext, pick_preferred_symbol};
use crate::model::{CodeGraph, NodeId};

/// The files whose items `raw_edges`' file can name beyond its direct imports.
pub fn reachable_files(
    raw_edges: &[EdgeRef],
    file_imports: &[String],
    graph: &CodeGraph,
    ctx: &ResolutionContext,
) -> Vec<String> {
    let mut files = file_imports.to_vec();
    for edge in raw_edges.iter().filter(|e| e.kind == EdgeKind::Imports) {
        for file in imported_by_parent(edge, graph, ctx) {
            if !files.contains(file) {
                files.push(file.clone());
            }
        }
    }
    add_reexported_files(&mut files, &ctx.reexports);
    files.retain(|file| !file_imports.contains(file));
    files
}

/// What a `use super::…` takes from the parent module's own imports: all of them for a glob
/// (`use super::*`), the module of that name for `use super::payload::x` when `payload` is not a
/// submodule but something the parent imported.
fn imported_by_parent<'a>(
    edge: &EdgeRef,
    graph: &CodeGraph,
    ctx: &'a ResolutionContext,
) -> Vec<&'a String> {
    let path = &edge.target_path_or_symbol;
    let ups = path.split("::").take_while(|segment| *segment == "super").count();
    let mut rest = path.split("::").skip(ups);
    let module = rest.next();
    let resolve = |path: &str| resolve_rust_path(&edge.source_file, path, graph, &ctx.rust_crates);
    if ups == 0 || (module.is_some() && (rest.next().is_none() || resolve(path).is_some())) {
        return Vec::new();
    }
    let parent = resolve(&vec!["super"; ups].join("::"));
    let imports = parent.and_then(|file| ctx.rust_imports.get(&file)).into_iter().flatten();
    imports.filter(|file| module.is_none_or(|name| is_module_file(file, name))).collect()
}

fn is_module_file(file: &str, module: &str) -> bool {
    let path = file.strip_suffix(".rs").unwrap_or(file);
    let path = path.strip_suffix("/mod").unwrap_or(path);
    path.rsplit('/').next() == Some(module)
}

/// The definition of `edge`'s target when exactly one of the `reachable` files has it.
pub fn resolve_reachable(
    edge: &EdgeRef,
    reachable: &[String],
    graph: &CodeGraph,
) -> Option<NodeId> {
    if reachable.is_empty()
        || !matches!(edge.kind, EdgeKind::Calls | EdgeKind::Implements | EdgeKind::Extends)
    {
        return None;
    }
    let callee = Callee::parse(&edge.target_path_or_symbol);
    let mut found =
        callee.candidates(graph).filter(|(_, file)| reachable.iter().any(|f| f == file));
    let (id, _) = found.next()?;
    found.next().is_none().then_some(id)
}

pub fn resolve_type(edge: &EdgeRef, file_imports: &[String], graph: &CodeGraph) -> Option<NodeId> {
    let name = Callee::parse(&edge.target_path_or_symbol).name;
    pick_preferred_symbol(name, &edge.source_file, file_imports, graph)
}

pub fn resolve_call(
    edge: &EdgeRef,
    file_imports: &[String],
    graph: &CodeGraph,
    ctx: &ResolutionContext,
) -> Option<NodeId> {
    let source = edge.source_file.as_str();
    let callee = Callee::parse(&edge.target_path_or_symbol);
    match callee.scope {
        // A bare name is the file's own function before anything a glob brings in.
        Scope::Bare => callee
            .candidates(graph)
            .find(|(_, file)| *file == source)
            .map(|(id, _)| id)
            .or_else(|| pick_preferred_symbol(callee.name, source, file_imports, graph)),
        Scope::Method => pick_preferred_symbol(callee.name, source, file_imports, graph),
        Scope::Type(owner) => resolve_member(&callee, owner, source, file_imports, graph),
        Scope::Module(path) => resolve_in_module(&callee, path, source, file_imports, graph, ctx),
    }
}

/// `Type::new`: the member of a type defined here or imported; else of the only type of that name.
fn resolve_member(
    callee: &Callee<'_>,
    owner: &str,
    source: &str,
    file_imports: &[String],
    graph: &CodeGraph,
) -> Option<NodeId> {
    let suffix = format!("::{owner}::{}", callee.name);
    let own = |file: &str| file == source || file_imports.iter().any(|f| f == file);
    if owner == "Self" {
        return callee.candidates(graph).find(|(_, file)| *file == source).map(|(id, _)| id);
    }
    let members: Vec<(NodeId, &str)> = callee
        .candidates(graph)
        .filter(|(id, _)| graph.get_node(*id).is_some_and(|node| node.id.ends_with(&suffix)))
        .collect();
    let near = members.iter().find(|(_, file)| own(file));
    near.or_else(|| members.first().filter(|_| members.len() == 1)).map(|(id, _)| *id)
}

/// `git::changed_files`, `crate::ui::green`, `anvil_core::git::diff`: the function in the file the
/// path leads to, in one it re-exports, or in the module of that name.
fn resolve_in_module(
    callee: &Callee<'_>,
    path: &str,
    source: &str,
    file_imports: &[String],
    graph: &CodeGraph,
    ctx: &ResolutionContext,
) -> Option<NodeId> {
    if let Some(file) = resolve_rust_path(source, path, graph, &ctx.rust_crates) {
        let mut files = vec![file];
        add_reexported_files(&mut files, &ctx.reexports);
        let found = callee.candidates(graph).find(|(_, file)| files.iter().any(|f| f == file));
        if let Some((id, _)) = found {
            return Some(id);
        }
    }
    let module = path.rsplit("::").next().unwrap_or(path);
    let named: Vec<(NodeId, &str)> =
        callee.candidates(graph).filter(|(_, file)| module_name(file) == module).collect();
    let imported = named.iter().find(|(_, file)| file_imports.iter().any(|f| f == file));
    let nearest = || named.iter().max_by_key(|(_, file)| shared_folders(file, source));
    imported.or_else(nearest).map(|(id, _)| *id)
}

/// `src/hook/gates.rs` and `src/hook/gates/mod.rs` are both `gates`; a crate root is its crate.
fn module_name(file: &str) -> &str {
    let stem = file.strip_suffix(".rs").unwrap_or(file);
    let stem = stem.strip_suffix("/mod").unwrap_or(stem);
    stem.rsplit('/').next().unwrap_or(stem)
}

fn shared_folders(a: &str, b: &str) -> usize {
    a.split('/').zip(b.split('/')).take_while(|(x, y)| x == y).count()
}

/// What stands in front of a called name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope<'a> {
    /// `f()`
    Bare,
    /// `x.f()`
    Method,
    /// `Type::f()`
    Type(&'a str),
    /// `a::b::f()`
    Module(&'a str),
}

struct Callee<'a> {
    name: &'a str,
    scope: Scope<'a>,
}

impl<'a> Callee<'a> {
    fn parse(target: &'a str) -> Self {
        let raw = target.split('<').next().unwrap_or("").trim();
        if let Some((_, method)) = raw.rsplit_once('.') {
            return Self { name: method.trim(), scope: Scope::Method };
        }
        let Some((path, name)) = raw.rsplit_once("::") else {
            return Self { name: raw, scope: Scope::Bare };
        };
        let owner = path.rsplit("::").next().unwrap_or(path);
        let is_type = owner.starts_with(|c: char| c.is_ascii_uppercase());
        let scope = if is_type { Scope::Type(owner) } else { Scope::Module(path) };
        Self { name: name.trim(), scope }
    }

    /// Every definition with this name, and its file.
    fn candidates<'g>(
        &'a self,
        graph: &'g CodeGraph,
    ) -> impl Iterator<Item = (NodeId, &'g str)> + use<'a, 'g> {
        let ids = graph.symbol_index.get(self.name).into_iter().flatten();
        ids.filter_map(|&id| graph.get_node(id).map(|node| (id, node)))
            .filter(|(_, node)| node.label == self.name && !self.name.is_empty())
            .map(|(id, node)| (id, node.file.as_str()))
    }
}
