//! Python import, inheritance, and call resolution.
//!
//! Imports resolve relative (`.`, `..`), from the repository root or `src/`, and from any source
//! tree of the repository ([`PythonModules`]). Calls resolve through the types the extractor
//! wrote into them: `Orchestrator.llm.stream` walks class `Orchestrator`, its attribute `llm`
//! (typed `LLM`, or built by a factory whose return type is known), then method `stream`,
//! following base classes. A call whose receiver type is unknown resolves to nothing rather
//! than to any method that happens to share its name.

use anvil_core::traits::{EdgeKind, EdgeRef, SymbolKind};

use crate::model::{CodeGraph, NodeId};
use crate::resolvers::join_normalized;
use crate::resolvers::python_modules::PythonModules;

/// How many base classes deep a member lookup follows.
const MAX_BASE_DEPTH: usize = 4;

/// Resolves Python imports, inheritance, and call targets to internal `NodeId`s.
pub fn resolve_python_edge(
    edge: &EdgeRef,
    file_imports: &[String],
    graph: &CodeGraph,
    modules: &PythonModules,
) -> Option<NodeId> {
    let lookup = Lookup { source_file: &edge.source_file, file_imports, graph };
    match edge.kind {
        EdgeKind::Imports => {
            resolve_python_import(&edge.source_file, &edge.target_path_or_symbol, graph, modules)
                .and_then(|rel| graph.node_by_id(&CodeGraph::file_node_id(&rel)).map(|(id, _)| id))
        }
        EdgeKind::Extends => {
            let name = last_segment(&edge.target_path_or_symbol);
            lookup.symbol(name, &[SymbolKind::Class])
        }
        EdgeKind::Calls => {
            let target = edge.target_path_or_symbol.trim();
            match target.strip_prefix("ref:") {
                // A function or method handed over as a callback: only a callable qualifies.
                Some(reference) => lookup.call(reference).filter(|&nid| {
                    graph.get_node(nid).is_some_and(|node| {
                        matches!(node.symbol_kind, Some(SymbolKind::Function | SymbolKind::Method))
                    })
                }),
                None => lookup.call(target),
            }
        }
        _ => None,
    }
}

/// Resolves a Python dotted or relative module specifier to a repository-relative file path.
pub fn resolve_python_import(
    source_file: &str,
    specifier: &str,
    graph: &CodeGraph,
    modules: &PythonModules,
) -> Option<String> {
    let trimmed = specifier.trim();
    if trimmed.is_empty() {
        return None;
    }

    let dots = trimmed.bytes().take_while(|&b| b == b'.').count();
    let rest = &trimmed[dots..];
    let mod_rel = rest.replace('.', "/");

    if dots > 0 {
        let mut dir = source_file.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        for _ in 1..dots {
            dir = dir.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        }
        return probe_relative_module(dir, &mod_rel, graph);
    }

    if let Some(found) = probe_python_file(&mod_rel, graph) {
        return Some(found);
    }
    let src_stem = join_normalized("src", &mod_rel);
    probe_python_file(&src_stem, graph).or_else(|| modules.resolve(source_file, &mod_rel))
}

/// Probes `package_dir/mod_rel`, then each enclosing package up to `package_dir` itself: importing
/// `.a.b` runs `a/__init__.py` (and the package's own `__init__.py`) first, and `from . import x`
/// names a package attribute when `x` is no submodule.
fn probe_relative_module(package_dir: &str, mod_rel: &str, graph: &CodeGraph) -> Option<String> {
    let mut segments: Vec<&str> = mod_rel.split('/').filter(|s| !s.is_empty()).collect();
    loop {
        let stem = join_normalized(package_dir, &segments.join("/"));
        if let Some(found) = probe_python_file(&stem, graph) {
            return Some(found);
        }
        segments.pop()?;
    }
}

fn probe_python_file(stem: &str, graph: &CodeGraph) -> Option<String> {
    let clean = stem.trim_end_matches('/');
    let candidates =
        [format!("{clean}.py"), format!("{clean}.pyi"), format!("{clean}/__init__.py")];
    candidates.into_iter().find(|c| graph.file_hashes.contains_key(c))
}

/// Symbol lookups seen from one source file and the files it imports.
struct Lookup<'a> {
    source_file: &'a str,
    file_imports: &'a [String],
    graph: &'a CodeGraph,
}

const CALLABLE: &[SymbolKind] = &[SymbolKind::Function, SymbolKind::Class];

impl Lookup<'_> {
    /// The target of a call as the extractor wrote it (`f`, `Foo.bar`, `mod.f`, `make().run`).
    fn call(&self, target: &str) -> Option<NodeId> {
        let segments: Vec<&str> = target.split('.').map(str::trim).collect();
        let (first, rest) = segments.split_first()?;
        if rest.iter().any(|seg| !is_identifier(seg)) {
            return None;
        }
        if rest.is_empty() {
            // A bare call names something imported or defined here, never a guess elsewhere.
            return is_identifier(first)
                .then(|| {
                    self.imported_symbol(first, CALLABLE)
                        .or_else(|| self.symbol_in(first, CALLABLE, self.source_file))
                })
                .flatten();
        }
        let classes = if let Some(factory) = first.strip_suffix("()") {
            let func = self.symbol(factory, &[SymbolKind::Function])?;
            self.returned_classes(func)
        } else if !is_identifier(first) {
            return None;
        } else if first.starts_with(|c: char| c.is_ascii_uppercase()) {
            vec![self.symbol(first, &[SymbolKind::Class])?]
        } else {
            // `module.func()` through `import module` / `from pkg import module`.
            return match rest {
                [name] => self.imported_symbol(name, CALLABLE),
                _ => None,
            };
        };
        self.member_chain(classes, rest)
    }

    /// Walks `class.a.b.method`: every middle segment is a typed attribute. A value that may be
    /// one of several classes (a factory's union) resolves to the member a shared base defines,
    /// else to the first class's.
    fn member_chain(&self, mut classes: Vec<NodeId>, segments: &[&str]) -> Option<NodeId> {
        let (last, middle) = segments.split_last()?;
        for attr in middle {
            let mut next = Vec::new();
            for class in &classes {
                let Some(attr_node) = self.member(*class, attr, 0) else { continue };
                for found in self.attribute_classes(attr_node) {
                    if !next.contains(&found) {
                        next.push(found);
                    }
                }
            }
            classes = next;
        }
        let mut members: Vec<NodeId> =
            classes.iter().filter_map(|class| self.member(*class, last, 0)).collect();
        if members.is_empty() {
            members =
                classes.iter().filter_map(|class| self.subclass_member(*class, last)).collect();
        }
        let first = *members.first()?;
        if members.iter().all(|m| *m == first) {
            return Some(first);
        }
        self.shared_base_member(&classes, last).or(Some(first))
    }

    /// The member `name` of a base class every one of `classes` derives from.
    fn shared_base_member(&self, classes: &[NodeId], name: &str) -> Option<NodeId> {
        let (first, others) = classes.split_first()?;
        let node = self.graph.get_node(*first)?;
        let bases = node.signature.as_deref().map(class_bases).unwrap_or_default();
        bases
            .iter()
            .filter_map(|base| self.symbol_near(base, &[SymbolKind::Class], &node.file))
            .filter(|base| others.iter().all(|other| self.derives_from(*other, *base, 0)))
            .find_map(|base| self.member(base, name, 0))
    }

    fn derives_from(&self, class: NodeId, base: NodeId, depth: usize) -> bool {
        if class == base {
            return true;
        }
        let Some(node) = self.graph.get_node(class) else {
            return false;
        };
        depth < MAX_BASE_DEPTH
            && node.signature.as_deref().map(class_bases).unwrap_or_default().iter().any(|b| {
                self.symbol_near(b, &[SymbolKind::Class], &node.file)
                    .is_some_and(|found| self.derives_from(found, base, depth + 1))
            })
    }

    /// `class.name`, defined on the class or one of its bases.
    fn member(&self, class: NodeId, name: &str, depth: usize) -> Option<NodeId> {
        let node = self.graph.get_node(class)?;
        let id = CodeGraph::symbol_node_id(&node.file, &format!("{}.{name}", node.label));
        if let Some((found, _)) = self.graph.node_by_id(&id) {
            return Some(found);
        }
        if depth >= MAX_BASE_DEPTH {
            return None;
        }
        let bases = node.signature.as_deref().map(class_bases).unwrap_or_default();
        bases
            .iter()
            .filter_map(|base| self.symbol_near(base, &[SymbolKind::Class], &node.file))
            .find_map(|base| self.member(base, name, depth + 1))
    }

    /// A method `name` a subclass of `class` defines: a base calling `self._hook()` that only its
    /// subclasses implement. The first by id when several do.
    fn subclass_member(&self, class: NodeId, name: &str) -> Option<NodeId> {
        let mut found: Vec<(&str, NodeId)> = self
            .graph
            .symbol_index
            .get(name)
            .into_iter()
            .flatten()
            .copied()
            .filter_map(|nid| {
                let node = self.graph.get_node(nid)?;
                if node.symbol_kind != Some(SymbolKind::Method) {
                    return None;
                }
                let owner_id = node.id.strip_suffix(&format!(".{name}"))?;
                let (owner, _) = self.graph.node_by_id(owner_id)?;
                (owner != class && self.derives_from(owner, class, 0))
                    .then_some((node.id.as_str(), nid))
            })
            .collect();
        found.sort_unstable();
        found.first().map(|(_, nid)| *nid)
    }

    /// The classes an attribute holds, from its `name: Type` or `name: factory()` signature.
    fn attribute_classes(&self, attr: NodeId) -> Vec<NodeId> {
        let spec = self
            .graph
            .get_node(attr)
            .filter(|node| node.symbol_kind == Some(SymbolKind::Variable))
            .and_then(|node| Some((node.signature.as_deref()?.split_once(": ")?.1.trim(), node)));
        let Some((spec, node)) = spec else {
            return Vec::new();
        };
        match spec.strip_suffix("()") {
            Some(factory) => self
                .symbol_near(factory, &[SymbolKind::Function], &node.file)
                .map(|func| self.returned_classes(func))
                .unwrap_or_default(),
            None => self.symbol_near(spec, &[SymbolKind::Class], &node.file).into_iter().collect(),
        }
    }

    /// The classes a function's `-> A | B` names.
    fn returned_classes(&self, func: NodeId) -> Vec<NodeId> {
        let ret = self
            .graph
            .get_node(func)
            .and_then(|node| Some((node.signature.as_deref()?.rsplit_once(" -> ")?.1, node)));
        let Some((ret, node)) = ret else {
            return Vec::new();
        };
        ret.split('|')
            .filter_map(|name| self.symbol_near(name.trim(), &[SymbolKind::Class], &node.file))
            .collect()
    }

    /// `name` among the imported files, then the source file, then the one definition in the repo.
    fn symbol(&self, name: &str, kinds: &[SymbolKind]) -> Option<NodeId> {
        self.imported_symbol(name, kinds)
            .or_else(|| self.symbol_in(name, kinds, self.source_file))
            .or_else(|| self.unique_symbol(name, kinds))
    }

    /// `name` as defined in one of the files the source file imports.
    fn imported_symbol(&self, name: &str, kinds: &[SymbolKind]) -> Option<NodeId> {
        self.candidates(name, kinds).find(|&nid| {
            self.graph.get_node(nid).is_some_and(|node| self.file_imports.contains(&node.file))
        })
    }

    /// `name` seen from `file` (where a type was written): that file, the caller's imports, the
    /// one definition in the repository.
    fn symbol_near(&self, name: &str, kinds: &[SymbolKind], file: &str) -> Option<NodeId> {
        self.symbol_in(name, kinds, file)
            .or_else(|| self.imported_symbol(name, kinds))
            .or_else(|| self.unique_symbol(name, kinds))
    }

    fn symbol_in(&self, name: &str, kinds: &[SymbolKind], file: &str) -> Option<NodeId> {
        self.candidates(name, kinds)
            .find(|&nid| self.graph.get_node(nid).is_some_and(|node| node.file == file))
    }

    fn unique_symbol(&self, name: &str, kinds: &[SymbolKind]) -> Option<NodeId> {
        let mut found = self
            .candidates(name, kinds)
            .filter(|&nid| self.graph.get_node(nid).is_some_and(|node| is_python_file(&node.file)));
        let first = found.next()?;
        found.next().is_none().then_some(first)
    }

    /// Top-level symbols named `name` of one of `kinds` (methods and attributes never qualify).
    fn candidates<'g>(
        &'g self,
        name: &'g str,
        kinds: &'g [SymbolKind],
    ) -> impl Iterator<Item = NodeId> + 'g {
        self.graph.symbol_index.get(name).into_iter().flatten().copied().filter(move |&nid| {
            self.graph.get_node(nid).is_some_and(|node| {
                node.label == name
                    && node.symbol_kind.is_some_and(|kind| kinds.contains(&kind))
                    && node.id.ends_with(&format!("::{name}"))
            })
        })
    }
}

/// Base class names from a `class Foo(A, B)` signature.
fn class_bases(signature: &str) -> Vec<String> {
    signature
        .split_once('(')
        .and_then(|(_, rest)| rest.strip_suffix(')'))
        .map(|list| {
            list.split(',').map(|b| b.trim().to_owned()).filter(|b| !b.is_empty()).collect()
        })
        .unwrap_or_default()
}

fn last_segment(text: &str) -> &str {
    text.rsplit('.').next().unwrap_or(text).trim()
}

fn is_identifier(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !text.starts_with(|c: char| c.is_ascii_digit())
}

fn is_python_file(file: &str) -> bool {
    file.ends_with(".py") || file.ends_with(".pyi")
}
