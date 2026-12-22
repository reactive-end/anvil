//! Which files a module passes on: TypeScript/JavaScript `export ... from` and Rust `pub use`.

use anvil_core::traits::{EdgeKind, EdgeRef, Language};
use rustc_hash::FxHashMap;

use super::{ResolutionContext, is_ts_family, rust, tsconfig};
use crate::model::{CodeGraph, GraphEdgeKind};

/// How many re-exports in a row are followed.
const MAX_LEVELS: usize = 3;

type FileLinks = FxHashMap<String, Vec<String>>;

fn link(links: &mut FileLinks, from: &str, to: String) {
    let targets = links.entry(from.to_owned()).or_default();
    if from != to && !targets.contains(&to) {
        targets.push(to);
    }
}

impl ResolutionContext {
    /// Records which files each TypeScript/JavaScript or Rust file re-exports, and which ones each
    /// Rust file imports: those the graph already links (files resolved earlier) and those the
    /// `pending` files about to be resolved name.
    pub fn index_reexports(&mut self, graph: &CodeGraph, pending: &[(Language, Vec<EdgeRef>)]) {
        let mut reexports = FileLinks::default();
        let mut rust_imports = FileLinks::default();
        for edge in &graph.edges {
            if edge.is_tombstone() || !edge.is_resolved() {
                continue;
            }
            let (Some(from), Some(to)) = (graph.get_node(edge.source), graph.get_node(edge.target))
            else {
                continue;
            };
            if from.file.is_empty() || to.file.is_empty() {
                continue;
            }
            if edge.kind == GraphEdgeKind::ReExports {
                link(&mut reexports, &from.file, to.file.clone());
            } else if edge.kind == GraphEdgeKind::Imports && from.file.ends_with(".rs") {
                link(&mut rust_imports, &from.file, to.file.clone());
            }
        }
        for (language, edges) in pending {
            for edge in edges {
                let links = match (edge.kind, language) {
                    (EdgeKind::ReExports, _) => &mut reexports,
                    (EdgeKind::Imports, Language::Rust) => &mut rust_imports,
                    _ => continue,
                };
                if let Some(to) = self.linked_file(*language, edge, graph) {
                    link(links, &edge.source_file, to);
                }
            }
        }
        self.reexports = reexports;
        self.rust_imports = rust_imports;
    }

    fn linked_file(&self, language: Language, edge: &EdgeRef, graph: &CodeGraph) -> Option<String> {
        let (from, target) = (&edge.source_file, &edge.target_path_or_symbol);
        if is_ts_family(language) {
            let rules = self.tsconfig.rules_for(from);
            return tsconfig::resolve_module_specifier(from, target, graph, rules);
        }
        (language == Language::Rust)
            .then(|| rust::resolve_rust_path(from, target, graph, &self.rust_crates))
            .flatten()
    }
}

/// Adds to `files` the ones they re-export, up to [`MAX_LEVELS`]: a function imported from a module
/// that re-exports it is defined in one of those files.
pub fn add_reexported_files(files: &mut Vec<String>, reexports: &FileLinks) {
    let mut start = 0;
    for _ in 0..MAX_LEVELS {
        let end = files.len();
        for i in start..end {
            let Some(targets) = reexports.get(&files[i]) else {
                continue;
            };
            for target in targets {
                if !files.contains(target) {
                    files.push(target.clone());
                }
            }
        }
        if files.len() == end {
            return;
        }
        start = end;
    }
}
