//! Pure-Rust GDScript (`.gd`) symbol/edge extractor and Tier 0 Godot 4 rules.

use std::sync::OnceLock;

use anvil_core::config::AnvilConfig;
use anvil_core::traits::{
    Diagnostic, EdgeKind, EdgeRef, FileAstFacts, Language, Severity, SymbolDef, SymbolKind,
};
use regex::Regex;

use super::{has_godot_allow, is_ident_char, push_diag};
use crate::extractors::ExtractState;

mod extract;
mod rules;
mod scan;
mod typing;

use extract::*;
use rules::*;
use scan::*;
use typing::*;

static PRELOAD_RE: OnceLock<Option<Regex>> = OnceLock::new();
static CONNECT_RE: OnceLock<Option<Regex>> = OnceLock::new();
static GD3_IDENT_RE: OnceLock<Option<Regex>> = OnceLock::new();
static GD3_CALL_RE: OnceLock<Option<Regex>> = OnceLock::new();
static GD3_KW_RE: OnceLock<Option<Regex>> = OnceLock::new();
static TODO_RE: OnceLock<Option<Regex>> = OnceLock::new();

struct GdLine<'a> {
    line: u32,
    raw: &'a str,
    raw_code: &'a str,
    code: String,
    comment: Option<&'a str>,
    starts_in_str: bool,
}

struct GdContext<'a> {
    file: &'a str,
    lines: &'a [GdLine<'a>],
    comments: Vec<Option<&'a str>>,
    config: &'a AnvilConfig,
    extends_character_body: bool,
    symbols: Vec<SymbolDef>,
    edges: Vec<EdgeRef>,
    diagnostics: Vec<Diagnostic>,
}

/// Analyzes a GDScript (`.gd`) source file.
pub fn analyze(
    normalized_file: &str,
    source: &str,
    blake3_hash: String,
    config: &AnvilConfig,
) -> FileAstFacts {
    let lines = scan_gd_lines(source);
    let comments = lines.iter().map(|l| l.comment).collect();
    let extends_character_body = detects_character_body(&lines);
    let mut ctx = GdContext {
        file: normalized_file,
        lines: &lines,
        comments,
        config,
        extends_character_body,
        symbols: Vec::new(),
        edges: Vec::new(),
        diagnostics: Vec::new(),
    };

    extract_all(&mut ctx);
    run_all_rules(&mut ctx);

    FileAstFacts {
        path: normalized_file.to_owned(),
        blake3_hash,
        language: Language::GdScript,
        symbols: ctx.symbols,
        edges: ctx.edges,
        diagnostics: ctx.diagnostics,
    }
}
