//! Kotlin `package`/import, `@Composable` call, and Gradle subproject resolution.

use std::fs;
use std::path::Path;

use anvil_core::traits::{EdgeKind, EdgeRef};
use rustc_hash::FxHashMap;

use crate::model::{CodeGraph, NodeId};
use crate::resolvers::{pick_preferred_symbol, pick_symbol_with_suffix};

/// Parses `settings.gradle.kts` / `settings.gradle` at `repo_root` and immediate child
/// directories (umbrella repositories) for `include(":mod")` subprojects.
pub fn load_gradle_subprojects(repo_root: &Path) -> FxHashMap<String, String> {
    let mut map = FxHashMap::default();
    load_gradle_dir(repo_root, "", &mut map);
    if let Ok(entries) = fs::read_dir(repo_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            load_gradle_dir(&path, name, &mut map);
        }
    }
    map
}

fn load_gradle_dir(dir: &Path, prefix: &str, map: &mut FxHashMap<String, String>) {
    for name in ["settings.gradle.kts", "settings.gradle"] {
        let Ok(content) = fs::read_to_string(dir.join(name)) else {
            continue;
        };
        for seg in content.split('"').chain(content.split('\'')) {
            if seg.starts_with(':') && seg.len() > 1 {
                let rel = seg.trim_start_matches(':').replace(':', "/");
                if prefix.is_empty() {
                    map.insert(seg.to_owned(), rel);
                } else {
                    map.insert(format!("{prefix}{seg}"), format!("{prefix}/{rel}"));
                }
            }
        }
    }
}

/// Extracts `package ...` declaration from Kotlin source text if present in the header.
pub fn extract_kotlin_package(source: &str) -> Option<String> {
    for line in source.lines().take(20) {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("package ") {
            let pkg = rest.trim_end_matches(';').trim();
            if !pkg.is_empty() {
                return Some(pkg.to_owned());
            }
        }
    }
    None
}

/// Resolves Kotlin imports, `@Composable` function calls, and class/interface delegations.
pub fn resolve_kotlin_edge(
    edge: &EdgeRef,
    file_imports: &[String],
    graph: &CodeGraph,
    gradle_subprojects: &FxHashMap<String, String>,
) -> Option<NodeId> {
    match edge.kind {
        EdgeKind::Imports => {
            resolve_kotlin_import(&edge.target_path_or_symbol, graph, gradle_subprojects)
        }
        EdgeKind::Calls => {
            let mut candidates = file_imports.to_vec();
            if let Some(pkg) = graph.file_packages.get(&edge.source_file)
                && let Some(same_pkg_files) = graph.kotlin_packages.get(pkg)
            {
                candidates.extend(same_pkg_files.iter().cloned());
            }
            let target = edge.target_path_or_symbol.split('<').next().unwrap_or("").trim();
            if let Some((prefix, member)) = target.rsplit_once('.') {
                let owner = prefix.rsplit('.').next().unwrap_or(prefix).trim();
                let member = member.trim();
                if owner.starts_with(|c: char| c.is_ascii_uppercase()) {
                    return typed_member_target(
                        owner,
                        member,
                        &edge.source_file,
                        &candidates,
                        graph,
                    );
                }
                // Lowercase receiver whose type is unknown: only match a top-level function
                // imported explicitly or defined in this file, never another class's method.
                return top_level_target(member, &edge.source_file, file_imports, graph);
            }
            bare_call_target(target, &edge.source_file, &candidates, graph)
        }
        EdgeKind::Extends | EdgeKind::Implements => {
            let sym = edge
                .target_path_or_symbol
                .split('<')
                .next()
                .unwrap_or(&edge.target_path_or_symbol)
                .rsplit('.')
                .next()
                .unwrap_or(&edge.target_path_or_symbol)
                .trim();

            let mut candidates = file_imports.to_vec();
            if let Some(pkg) = graph.file_packages.get(&edge.source_file)
                && let Some(same_pkg_files) = graph.kotlin_packages.get(pkg)
            {
                candidates.extend(same_pkg_files.iter().cloned());
            }
            pick_preferred_symbol(sym, &edge.source_file, &candidates, graph)
        }
        _ => None,
    }
}

/// A bare `name(...)`: a member of the caller's own file first (its class's methods), then a
/// top-level function or class of an imported or same-package file. Another class's method of
/// the same name (often `private`) is never what a bare call reaches.
fn bare_call_target(
    name: &str,
    source_file: &str,
    candidates: &[String],
    graph: &CodeGraph,
) -> Option<NodeId> {
    let ids = graph.symbol_index.get(name)?;
    let nodes = || ids.iter().filter_map(|&nid| graph.get_node(nid).map(|n| (nid, n)));
    nodes()
        .find(|(_, n)| n.label == name && n.file == source_file)
        .or_else(|| {
            nodes().find(|(_, n)| {
                n.label == name
                    && n.id.ends_with(&format!("::{name}"))
                    && candidates.contains(&n.file)
            })
        })
        .map(|(nid, _)| nid)
}

fn typed_member_target(
    owner: &str,
    member: &str,
    source_file: &str,
    candidates: &[String],
    graph: &CodeGraph,
) -> Option<NodeId> {
    let suffix = format!("::{owner}.{member}");
    pick_symbol_with_suffix(member, &suffix, source_file, candidates, graph)
}

fn top_level_target(
    name: &str,
    source_file: &str,
    file_imports: &[String],
    graph: &CodeGraph,
) -> Option<NodeId> {
    let suffix = format!("::{name}");
    pick_symbol_with_suffix(name, &suffix, source_file, file_imports, graph)
}

/// Every other file of the package a Kotlin `import pkg.*` names: the importer can use any of
/// them. Empty for other edges and for `import Type.*` (members of a class, not a package).
pub fn wildcard_import_files(edge: &EdgeRef, graph: &CodeGraph) -> Vec<NodeId> {
    if edge.kind != EdgeKind::Imports {
        return Vec::new();
    }
    let Some(files) = edge
        .target_path_or_symbol
        .trim()
        .strip_suffix(".*")
        .and_then(|pkg| graph.kotlin_packages.get(pkg))
    else {
        return Vec::new();
    };
    files
        .iter()
        .filter(|file| **file != edge.source_file)
        .filter_map(|file| graph.node_by_id(&CodeGraph::file_node_id(file)).map(|(id, _)| id))
        .collect()
}

fn resolve_kotlin_import(
    target: &str,
    graph: &CodeGraph,
    gradle_subprojects: &FxHashMap<String, String>,
) -> Option<NodeId> {
    let trimmed = target.trim();
    if let Some(pkg) = trimmed.strip_suffix(".*") {
        return match graph.kotlin_packages.get(pkg) {
            Some(files) => files.first().and_then(|first| {
                graph.node_by_id(&CodeGraph::file_node_id(first)).map(|(id, _)| id)
            }),
            // `import com.app.Color.*` imports the members of `Color`, which this resolves.
            None => resolve_kotlin_import(pkg, graph, gradle_subprojects),
        };
    }

    let (pkg, sym) = trimmed.rsplit_once('.')?;
    if let Some(pkg_files) = graph.kotlin_packages.get(pkg) {
        if let Some(sym_node) = pick_preferred_symbol(sym, "", pkg_files, graph) {
            return Some(sym_node);
        }
        let exact_name = format!("{sym}.kt");
        if let Some(matching) =
            pkg_files.iter().find(|f| f.rsplit('/').next() == Some(exact_name.as_str()))
            && let Some((id, _)) = graph.node_by_id(&CodeGraph::file_node_id(matching))
        {
            return Some(id);
        }
    }

    let pkg_path = pkg.replace('.', "/");
    if let Some(sub_hit) = probe_gradle_subprojects(graph, gradle_subprojects, &pkg_path, sym) {
        return Some(sub_hit);
    }

    let suffix = format!("{pkg_path}/{sym}.kt");
    if let Some(hit) = graph
        .file_hashes
        .keys()
        .find(|f| f.ends_with(&suffix))
        .and_then(|f| graph.node_by_id(&CodeGraph::file_node_id(f)).map(|(id, _)| id))
    {
        return Some(hit);
    }

    if pkg.contains('.') {
        return resolve_kotlin_import(pkg, graph, gradle_subprojects);
    }
    None
}

fn probe_gradle_subprojects(
    graph: &CodeGraph,
    subprojects: &FxHashMap<String, String>,
    pkg_path: &str,
    sym: &str,
) -> Option<NodeId> {
    const SRC_ROOTS: &[&str] =
        &["src/main/kotlin", "src/commonMain/kotlin", "src/main/java", "src"];
    for sub_rel in subprojects.values() {
        for src_root in SRC_ROOTS {
            let candidate = format!("{sub_rel}/{src_root}/{pkg_path}/{sym}.kt");
            if graph.file_hashes.contains_key(&candidate)
                && let Some((id, _)) = graph.node_by_id(&CodeGraph::file_node_id(&candidate))
            {
                return Some(id);
            }
        }
        if let Some(ids) = graph.symbol_index.get(sym) {
            let prefix = format!("{sub_rel}/");
            for &nid in ids {
                if let Some(node) = graph.get_node(nid)
                    && node.label == sym
                    && node.file.starts_with(&prefix)
                {
                    return Some(nid);
                }
            }
        }
    }
    None
}
