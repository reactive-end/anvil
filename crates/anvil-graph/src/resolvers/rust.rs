//! Rust `mod`, `use crate::`, `use super::`, workspace crate, and symbol resolution.

use anvil_core::traits::{EdgeKind, EdgeRef};
use rustc_hash::FxHashMap;

use crate::model::{CodeGraph, NodeId};
use crate::resolvers::{ResolutionContext, join_normalized, rust_symbols};

pub use crate::resolvers::rust_cargo::load_rust_crates;

/// Resolves Rust `mod` declarations, `use` paths, trait impls, and calls to `NodeId`s.
pub fn resolve_rust_edge(
    edge: &EdgeRef,
    file_imports: &[String],
    graph: &CodeGraph,
    ctx: &ResolutionContext,
) -> Option<NodeId> {
    match edge.kind {
        EdgeKind::Imports | EdgeKind::ReExports => {
            let target = &edge.target_path_or_symbol;
            let file = resolve_rust_path(&edge.source_file, target, graph, &ctx.rust_crates)?;
            graph.node_by_id(&CodeGraph::file_node_id(&file)).map(|(id, _)| id)
        }
        EdgeKind::Calls => rust_symbols::resolve_call(edge, file_imports, graph, ctx),
        EdgeKind::Implements | EdgeKind::Extends => {
            rust_symbols::resolve_type(edge, file_imports, graph)
        }
        _ => None,
    }
}

/// The file a `use` path or `mod` name leads to from `source_file`.
pub(super) fn resolve_rust_path(
    source_file: &str,
    target: &str,
    graph: &CodeGraph,
    rust_crates: &FxHashMap<String, String>,
) -> Option<String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed.contains("::") && !matches!(trimmed, "crate" | "super") {
        // `mod name;`, or a crate named on its own in `shop_core::total()`.
        return resolve_rust_mod(source_file, trimmed, graph).or_else(|| {
            rust_crates.get(trimmed).and_then(|src_root| crate_root_file(src_root, graph))
        });
    }
    let segs: Vec<&str> = trimmed.split("::").filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        return None;
    }

    match segs[0] {
        "crate" if segs.len() == 1 => {
            crate_root_file(&find_crate_src_root(source_file, rust_crates), graph)
        }
        "crate" => {
            let src_root = find_crate_src_root(source_file, rust_crates);
            probe_rust_segments(&src_root, &segs[1..], graph)
                .or_else(|| probe_crate_root_fallback(&src_root, &segs[1..], graph))
        }
        "super" => resolve_super_use(source_file, &segs, graph),
        "self" => {
            let sub_dir = current_submodule_dir(source_file);
            probe_rust_segments(&sub_dir, &segs[1..], graph)
        }
        first => match rust_crates.get(first) {
            Some(src_root) => probe_rust_segments(src_root, &segs[1..], graph)
                .or_else(|| probe_crate_root_fallback(src_root, &segs[1..], graph)),
            // `pub use audit::run` next to `mod audit;`: a path from the file's own module.
            None => probe_rust_segments(&current_submodule_dir(source_file), &segs, graph),
        },
    }
}

fn resolve_rust_mod(source_file: &str, mod_name: &str, graph: &CodeGraph) -> Option<String> {
    let dir = source_file.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let fname = source_file.rsplit('/').next().unwrap_or(source_file);
    let mut candidates = Vec::with_capacity(4);
    if !matches!(fname, "mod.rs" | "lib.rs" | "main.rs")
        && let Some(stem) = fname.strip_suffix(".rs")
    {
        let sub = join_normalized(dir, stem);
        candidates.push(join_normalized(&sub, &format!("{mod_name}.rs")));
        candidates.push(join_normalized(&sub, &format!("{mod_name}/mod.rs")));
    }
    candidates.push(join_normalized(dir, &format!("{mod_name}.rs")));
    candidates.push(join_normalized(dir, &format!("{mod_name}/mod.rs")));

    candidates.into_iter().find(|c| graph.file_hashes.contains_key(c))
}

fn resolve_super_use(source_file: &str, segs: &[&str], graph: &CodeGraph) -> Option<String> {
    let ups = segs.iter().take_while(|&&s| s == "super").count();
    let rest = &segs[ups..];
    let fname = source_file.rsplit('/').next().unwrap_or(source_file);
    let mut dir = source_file.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let extra_pops =
        if matches!(fname, "mod.rs" | "lib.rs" | "main.rs") { ups } else { ups.saturating_sub(1) };
    for _ in 0..extra_pops {
        dir = dir.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    }
    if rest.is_empty() {
        return module_file_of_dir(dir, graph);
    }
    probe_rust_segments(dir, rest, graph)
        .or_else(|| (rest.len() == 1).then(|| module_file_of_dir(dir, graph)).flatten())
}

/// The file of the module whose children live in `dir`: `dir.rs`, `dir/mod.rs`, or the crate
/// root when `dir` is the crate's source directory.
fn module_file_of_dir(dir: &str, graph: &CodeGraph) -> Option<String> {
    if !dir.is_empty() {
        for candidate in [format!("{dir}.rs"), format!("{dir}/mod.rs")] {
            if graph.file_hashes.contains_key(&candidate) {
                return Some(candidate);
            }
        }
    }
    crate_root_file(dir, graph)
}

fn crate_root_file(src_root: &str, graph: &CodeGraph) -> Option<String> {
    ["lib.rs", "main.rs"]
        .into_iter()
        .map(|root_file| join_normalized(src_root, root_file))
        .find(|candidate| graph.file_hashes.contains_key(candidate))
}

fn current_submodule_dir(source_file: &str) -> String {
    let dir = source_file.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let fname = source_file.rsplit('/').next().unwrap_or(source_file);
    if matches!(fname, "mod.rs" | "lib.rs" | "main.rs") {
        dir.to_owned()
    } else {
        let stem = fname.strip_suffix(".rs").unwrap_or(fname);
        join_normalized(dir, stem)
    }
}

fn find_crate_src_root(source_file: &str, rust_crates: &FxHashMap<String, String>) -> String {
    let mut best: Option<&str> = None;
    for root in rust_crates.values() {
        let prefix = format!("{root}/");
        if source_file.starts_with(&prefix) && best.is_none_or(|b| root.len() > b.len()) {
            best = Some(root.as_str());
        }
    }
    if let Some(found) = best {
        return found.to_owned();
    }
    if let Some((prefix, _)) = source_file.split_once("/src/") {
        return format!("{prefix}/src");
    }
    "src".to_owned()
}

fn probe_rust_segments(base_dir: &str, segs: &[&str], graph: &CodeGraph) -> Option<String> {
    for len in (1..=segs.len()).rev() {
        let mod_path = segs[..len].join("/");
        let stem = join_normalized(base_dir, &mod_path);
        let rs_file = format!("{stem}.rs");
        if graph.file_hashes.contains_key(&rs_file) {
            return Some(rs_file);
        }
        let mod_rs = format!("{stem}/mod.rs");
        if graph.file_hashes.contains_key(&mod_rs) {
            return Some(mod_rs);
        }
    }
    None
}

fn probe_crate_root_fallback(base_dir: &str, segs: &[&str], graph: &CodeGraph) -> Option<String> {
    if segs.len() != 1 {
        return None;
    }
    crate_root_file(base_dir, graph)
}
