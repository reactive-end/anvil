//! Pure-Rust analyzers for infrastructure code the graph should connect to the application:
//! Terraform (`.tf`, `.tfvars`, `.hcl`) and shell scripts (`.sh`, `.bash`, `.zsh`, `.ps1`).

pub mod shell;
pub mod terraform;

use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_core::traits::{EdgeKind, EdgeRef, FileAstFacts, Language};

use crate::rules::root_hygiene;

/// Analyzes a Terraform or shell file without tree-sitter.
pub fn analyze_infra(
    path: &Path,
    normalized_file: &str,
    source: &str,
    blake3_hash: String,
    language: Language,
    config: &AnvilConfig,
) -> FileAstFacts {
    let (symbols, edges) = match language {
        Language::Terraform => terraform::analyze(normalized_file, source),
        Language::Shell => shell::analyze(normalized_file, source),
        _ => (Vec::new(), Vec::new()),
    };
    let mut facts = FileAstFacts {
        path: normalized_file.to_owned(),
        blake3_hash,
        language,
        symbols,
        edges,
        diagnostics: Vec::new(),
    };
    if let Some(diag) = root_hygiene::check_root_hygiene(path, normalized_file, config) {
        facts.diagnostics.push(diag);
    }
    facts
}

/// `dir/rel` with `.` and `..` segments folded; `None` when it climbs above the root.
pub(crate) fn join_relative(dir: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for seg in rel.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// The folder part of a repository-relative file path.
pub(crate) fn parent_dir(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// Records an edge once per `(source symbol, target)`.
pub(crate) fn push_edge(
    edges: &mut Vec<EdgeRef>,
    file: &str,
    source_symbol: Option<String>,
    target: String,
    kind: EdgeKind,
    line: u32,
) {
    if edges.iter().any(|e| e.source_symbol == source_symbol && e.target_path_or_symbol == target) {
        return;
    }
    edges.push(EdgeRef {
        source_file: file.to_owned(),
        source_symbol,
        target_path_or_symbol: target,
        kind,
        line,
    });
}
