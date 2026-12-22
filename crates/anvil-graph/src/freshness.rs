//! `SymbolFreshnessProvider` implementations for `CodeGraph` and `CodeGraphEngine`.

use std::fs;

use anvil_core::traits::{FreshnessReport, FreshnessState, SymbolFreshnessProvider};
use anyhow::Result;

use crate::CodeGraphEngine;
use crate::model::CodeGraph;

impl SymbolFreshnessProvider for CodeGraph {
    /// Judges by the graph alone: with no repository at hand, a file the graph does not hold is
    /// reported as gone.
    fn check_freshness(
        &self,
        related_files: &[String],
        related_symbols: &[String],
    ) -> Result<FreshnessReport> {
        for raw_file in related_files {
            let norm = Self::normalize_rel_path(raw_file);
            if !self.file_hashes.contains_key(&norm) {
                return Ok(stale(format!(
                    "Referenced file `{norm}` no longer exists in code graph"
                )));
            }
        }
        Ok(missing_symbol(self, related_symbols).unwrap_or_else(fresh))
    }
}

impl SymbolFreshnessProvider for CodeGraphEngine {
    /// Judges files by the disk, because the graph holds only source code: a manifest, a workflow
    /// or a document is linked from memories too. The graph adds what it knows about code files,
    /// their hash and their symbols.
    fn check_freshness(
        &self,
        related_files: &[String],
        related_symbols: &[String],
    ) -> Result<FreshnessReport> {
        let files: Vec<String> =
            related_files.iter().map(|raw| CodeGraph::normalize_rel_path(raw)).collect();
        if let Some(gone) = files.iter().find(|file| !self.repo_root.join(file).exists()) {
            return Ok(stale(format!("File `{gone}` is missing on disk")));
        }
        if let Some(report) = missing_symbol(&self.graph, related_symbols) {
            return Ok(report);
        }
        for file in &files {
            let Some(known) = self.graph.file_hashes.get(file) else { continue };
            let live = fs::read(self.repo_root.join(file))
                .map(|bytes| blake3::hash(&bytes).to_hex().to_string());
            if live.ok().as_ref() != Some(known) {
                return Ok(FreshnessReport {
                    state: FreshnessState::NeedsVerification,
                    reason: Some(format!("File `{file}` changed on disk since last graph update")),
                });
            }
        }
        Ok(fresh())
    }
}

fn fresh() -> FreshnessReport {
    FreshnessReport { state: FreshnessState::Fresh, reason: None }
}

fn stale(reason: String) -> FreshnessReport {
    FreshnessReport { state: FreshnessState::Stale, reason: Some(reason) }
}

fn missing_symbol(graph: &CodeGraph, related_symbols: &[String]) -> Option<FreshnessReport> {
    let gone = related_symbols.iter().find(|sym| !has_symbol(graph, sym))?;
    Some(stale(format!("Referenced symbol `{gone}` was not found in code graph")))
}

fn has_symbol(graph: &CodeGraph, sym: &str) -> bool {
    if graph.contains_node_id(sym) || graph.symbol_index.contains_key(sym) {
        return true;
    }
    let suffix = format!("::{sym}");
    graph.nodes.iter().any(|n| {
        !n.is_tombstone() && (n.label.eq_ignore_ascii_case(sym) || n.id.ends_with(&suffix))
    })
}
