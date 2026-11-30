//! Tier 0 deterministic AST rule orchestration and structured `anvil-allow` validation.

pub mod assumptions;
pub mod barrels;
pub mod commented_code;
pub mod comments;
pub mod debug_helpers;
pub mod escape_hatches;
pub mod php_hygiene;
pub mod root_hygiene;
pub mod strict_types;
pub mod swallowed_errors;

use std::path::Path;

use anvil_core::allow_marker;
use anvil_core::config::AnvilConfig;
use anvil_core::git::LineChanges;
use anvil_core::traits::{Diagnostic, Language, Severity};
use tree_sitter::{Node, Point};

/// Rules reported only on lines the pending change adds, so existing code does not block an edit
/// next to it.
pub const NEW_CODE_ONLY_RULES: &[&str] =
    &[swallowed_errors::RULE, debug_helpers::RULE, commented_code::RULE];

/// `true` when any finding belongs to a rule that only applies to added lines.
pub fn has_new_code_only_findings(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.iter().any(|d| NEW_CODE_ONLY_RULES.contains(&d.rule.as_str()))
}

/// Drops findings of [`NEW_CODE_ONLY_RULES`] whose lines (`line..=end_line`) the pending change
/// did not touch in `rel`: no line added there and no line removed inside them. With `changes`
/// unknown (`None`) every finding is kept.
pub fn retain_new_code_findings(
    rel: &str,
    diagnostics: &mut Vec<Diagnostic>,
    changes: Option<&LineChanges>,
) {
    let Some(changes) = changes else {
        return;
    };
    diagnostics.retain(|d| {
        !NEW_CODE_ONLY_RULES.contains(&d.rule.as_str())
            || changes.touches(rel, d.line, d.end_line.unwrap_or(d.line).max(d.line))
    });
}

/// Per-file state shared across Tier 0 AST rules during a single walk.
pub struct RuleState<'a> {
    pub file: &'a str,
    pub path: &'a Path,
    pub source: &'a str,
    pub lines: Vec<&'a str>,
    pub language: Language,
    pub config: &'a AnvilConfig,
    pub root: Option<Node<'a>>,
    pub diagnostics: Vec<Diagnostic>,
}

impl<'a> RuleState<'a> {
    /// Creates rule state for a single analyzed file.
    pub fn new(
        file: &'a str,
        path: &'a Path,
        source: &'a str,
        language: Language,
        config: &'a AnvilConfig,
        root: Option<Node<'a>>,
    ) -> Self {
        Self {
            file,
            path,
            source,
            lines: source.lines().collect(),
            language,
            config,
            root,
            diagnostics: Vec::new(),
        }
    }

    /// Returns a 1-based line slice if in bounds.
    pub fn line_text(&self, line_1based: u32) -> Option<&'a str> {
        let idx = line_1based.checked_sub(1)? as usize;
        self.lines.get(idx).copied()
    }
}

/// Returns true when `kind` represents an AST comment node across supported grammars.
pub fn is_comment_kind(kind: &str) -> bool {
    matches!(
        kind,
        "comment"
            | "line_comment"
            | "block_comment"
            | "documentation_comment"
            | "documentation_block_comment"
            | "multiline_comment"
            | "html_comment"
            | "js_comment"
    )
}

/// Returns true if `line_1based` or the immediately preceding line contains a structured
/// `anvil-allow(<rule>): <reason> [<ref>]` marker inside a real AST comment node
/// whose `<rule>` matches `rule_id` (or `all`).
pub fn has_anvil_allow(state: &RuleState<'_>, line_1based: u32, rule_id: &str) -> bool {
    if !state.config.allowed_escapes.iter().any(|item| item == "anvil-allow") {
        return false;
    }
    let candidates = [Some(line_1based), line_1based.checked_sub(1)];
    candidates.into_iter().flatten().any(|cand_line| {
        state.line_text(cand_line).is_some_and(|line_str| {
            allow_marker::find_markers(line_str).iter().any(|marker| {
                allow_marker::rule_covers(marker.rule, rule_id)
                    && is_in_comment_node(state.root, cand_line, marker.start)
            })
        })
    })
}

/// What [`report_error`] reports: the rule, where the flagged construct ends, and the advice.
pub struct Finding<'r> {
    pub rule: &'r str,
    pub end_line: Option<u32>,
    pub message: String,
    pub suggestion: &'r str,
}

/// Reports `finding` as an error at `node` unless an `anvil-allow(<rule>)` covers its line.
pub fn report_error(node: Node<'_>, state: &mut RuleState<'_>, finding: Finding<'_>) {
    let line = node.start_position().row as u32 + 1;
    if has_anvil_allow(state, line, finding.rule) {
        return;
    }
    state.diagnostics.push(Diagnostic {
        rule: finding.rule.to_owned(),
        severity: Severity::Error,
        file: state.file.to_owned(),
        line,
        column: node.start_position().column as u32 + 1,
        end_line: finding.end_line,
        message: finding.message,
        suggestion: Some(finding.suggestion.to_owned()),
    });
}

fn is_in_comment_node(root: Option<Node<'_>>, line_1based: u32, col_bytes: usize) -> bool {
    let Some(root_node) = root else {
        return false;
    };
    let row = line_1based.saturating_sub(1) as usize;
    let point = Point::new(row, col_bytes);
    let Some(mut cur) = root_node.descendant_for_point_range(point, point) else {
        return false;
    };
    loop {
        if is_comment_kind(cur.kind()) {
            return true;
        }
        match cur.parent() {
            Some(parent) => cur = parent,
            None => return false,
        }
    }
}

/// Evaluates node-level Tier 0 AST rules during the single tree-sitter traversal.
pub fn check_node(node: Node<'_>, state: &mut RuleState<'_>) {
    if is_comment_kind(node.kind()) {
        comments::check_comment_node(node, state);
        commented_code::check_comment_node(node, state);
        escape_hatches::check_comment_escape(node, state);
        return;
    }

    escape_hatches::check_ast_escape(node, state);
    strict_types::check_node(node, state);
    assumptions::check_node(node, state);
    php_hygiene::check_node(node, state);
    debug_helpers::check_node(node, state);
    swallowed_errors::check_node(node, state);
}

/// Evaluates file-level structural rules (barrels, strict_types, root hygiene) after or around the AST walk.
pub fn check_file_level(root: Option<Node<'_>>, state: &mut RuleState<'_>) {
    if let Some(root_node) = root {
        barrels::check_barrel(root_node, state);
        strict_types::check_php_strict_types(root_node, state);
    }
    if let Some(diag) = root_hygiene::check_root_hygiene(state.path, state.file, state.config) {
        state.diagnostics.push(diag);
    }
}
