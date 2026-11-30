//! Pure-Rust analyzer for Godot 4 files (`.gd`, `.tscn`, `.tres`, `.gdshader`).

pub mod gdscript;
pub mod scene;

use std::path::Path;

use anvil_core::allow_marker;
use anvil_core::config::AnvilConfig;
use anvil_core::traits::{Diagnostic, FileAstFacts, Language, Severity};

use crate::rules::root_hygiene;

/// Analyzes a Godot `.gd`, `.tscn`, `.tres`, or `.gdshader` file without tree-sitter.
pub fn analyze_godot(
    path: &Path,
    normalized_file: &str,
    source: &str,
    blake3_hash: String,
    language: Language,
    config: &AnvilConfig,
) -> FileAstFacts {
    let mut facts = match language {
        Language::GdScript => gdscript::analyze(normalized_file, source, blake3_hash, config),
        Language::GodotScene => scene::analyze(path, normalized_file, source, blake3_hash, config),
        Language::GdShader => FileAstFacts {
            path: normalized_file.to_owned(),
            blake3_hash,
            language: Language::GdShader,
            symbols: Vec::new(),
            edges: Vec::new(),
            diagnostics: Vec::new(),
        },
        _ => FileAstFacts {
            path: normalized_file.to_owned(),
            blake3_hash,
            language,
            symbols: Vec::new(),
            edges: Vec::new(),
            diagnostics: Vec::new(),
        },
    };

    if let Some(diag) = root_hygiene::check_root_hygiene(path, normalized_file, config) {
        facts.diagnostics.push(diag);
    }

    facts
}

pub(crate) fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

pub(crate) fn has_godot_allow(
    comments: &[Option<&str>],
    line_1based: u32,
    rule_id: &str,
    config: &AnvilConfig,
) -> bool {
    if !config.allowed_escapes.iter().any(|item| item == "anvil-allow") {
        return false;
    }

    let candidates = [Some(line_1based), line_1based.checked_sub(1)];
    candidates.into_iter().flatten().any(|cand_line| {
        matches!(
            cand_line.checked_sub(1).and_then(|i| comments.get(i as usize)),
            Some(Some(comment)) if allow_marker::allows(comment, rule_id)
        )
    })
}

pub(crate) fn push_diag(
    diagnostics: &mut Vec<Diagnostic>,
    rule: &str,
    severity: Severity,
    file: &str,
    pos: (u32, u32),
    message: String,
    suggestion: Option<&str>,
) {
    diagnostics.push(Diagnostic {
        rule: rule.to_owned(),
        severity,
        file: file.to_owned(),
        line: pos.0,
        column: pos.1.max(1),
        end_line: None,
        message,
        suggestion: suggestion.map(str::to_owned),
    });
}
