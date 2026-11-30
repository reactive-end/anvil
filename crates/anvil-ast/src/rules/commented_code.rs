//! Tier 0 rule: block code left commented out by the pending change.
//!
//! A run of consecutive line comments (or one block comment) counts as code when every line
//! reads like code (ends in `;`, `{`, `}`, `)`, `]`, `,` or starts with a declaration keyword)
//! and the text, comment markers removed, parses cleanly in the file's own language. Prose
//! fails the parse, so explanations, links, and labels are left alone; doc comments, shebangs,
//! and `anvil-allow` markers are never read as code. Version control keeps the old code.

use anvil_core::traits::Language;
use tree_sitter::Node;

use super::{Finding, RuleState, is_comment_kind, report_error};
use crate::parser::parse_source;

/// Rule id; reported only on lines the pending change touches (see `rules::NEW_CODE_ONLY_RULES`).
pub const RULE: &str = "no-commented-out-code";

/// Words that open a code line in the supported languages.
const CODE_KEYWORDS: &[&str] = &[
    "return", "import", "export", "const", "let", "var", "function", "class", "if", "for", "while",
    "fn", "pub", "use", "impl", "def", "from", "val", "fun", "await", "throw",
];

/// Inspects a comment node; a run of line comments is judged once, from its first line.
pub fn check_comment_node(node: Node<'_>, state: &mut RuleState<'_>) {
    let Some(marker) = line_marker(state.language) else {
        return;
    };
    let Some(first_text) = comment_text(node, state) else {
        return;
    };
    let is_block = first_text.starts_with("/*");
    if !is_block && (!first_text.starts_with(marker) || continues_run(node, state, marker)) {
        return;
    }
    let run = if is_block { vec![node] } else { collect_run(node, state, marker) };
    let Some(last) = run.last() else {
        return;
    };
    let body = strip_markers(&run, state, marker);
    if !looks_like_code(&body, state.language) {
        return;
    }
    let finding = Finding {
        rule: RULE,
        end_line: Some(last.end_position().row as u32 + 1),
        message: "Code left commented out".to_owned(),
        suggestion: "Delete it (version control keeps the old code); if it is an example readers need, put it in a doc comment or add `anvil-allow(no-commented-out-code): <reason> [<ref>]`",
    };
    report_error(node, state, finding);
}

/// The line-comment marker of languages whose grammar can re-parse the commented text.
fn line_marker(language: Language) -> Option<&'static str> {
    match language {
        Language::TypeScript
        | Language::Tsx
        | Language::JavaScript
        | Language::Jsx
        | Language::Rust
        | Language::Kotlin
        | Language::Dart
        | Language::Php => Some("//"),
        Language::Python => Some("#"),
        _ => None,
    }
}

/// The comment's text when it stands on its own line and is no doc comment, shebang, or marker.
fn comment_text<'a>(node: Node<'_>, state: &RuleState<'a>) -> Option<&'a str> {
    let text = node.utf8_text(state.source.as_bytes()).ok()?.trim_end();
    let is_doc = ["///", "//!", "/**", "/*!", "#!"].iter().any(|p| text.starts_with(p));
    let own_line = state.line_text(node.start_position().row as u32 + 1).is_some_and(|line| {
        line.get(..node.start_position().column).is_some_and(|before| before.trim().is_empty())
    });
    (!is_doc && own_line && !text.contains("anvil-allow")).then_some(text)
}

fn is_line_comment_after(
    prev: Node<'_>,
    node: Node<'_>,
    state: &RuleState<'_>,
    marker: &str,
) -> bool {
    is_comment_kind(prev.kind())
        && prev.start_position().row + 1 == node.start_position().row
        && comment_text(prev, state).is_some_and(|t| t.starts_with(marker) && !t.starts_with("/*"))
}

/// `true` when the previous line is a line comment of the same run (already judged).
fn continues_run(node: Node<'_>, state: &RuleState<'_>, marker: &str) -> bool {
    node.prev_sibling().is_some_and(|prev| is_line_comment_after(prev, node, state, marker))
}

fn collect_run<'t>(node: Node<'t>, state: &RuleState<'_>, marker: &str) -> Vec<Node<'t>> {
    let mut run = vec![node];
    let mut cur = node;
    while let Some(next) = cur.next_sibling() {
        if !is_line_comment_after(cur, next, state, marker) || comment_text(next, state).is_none() {
            break;
        }
        if !is_comment_kind(next.kind()) {
            break;
        }
        run.push(next);
        cur = next;
    }
    run
}

fn strip_markers(run: &[Node<'_>], state: &RuleState<'_>, marker: &str) -> String {
    let mut body = String::new();
    for node in run {
        let text = node.utf8_text(state.source.as_bytes()).unwrap_or_default();
        let inner = text.strip_prefix("/*").and_then(|t| t.strip_suffix("*/"));
        let lines: Vec<&str> = match inner {
            Some(block) => block.lines().map(|l| l.trim_start().trim_start_matches('*')).collect(),
            None => vec![text.trim_start().strip_prefix(marker).unwrap_or(text)],
        };
        for line in lines {
            body.push_str(line.strip_prefix(' ').unwrap_or(line));
            body.push('\n');
        }
    }
    body
}

fn looks_like_code(body: &str, language: Language) -> bool {
    let lines: Vec<&str> = body.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    !lines.is_empty()
        && lines.iter().all(|line| is_code_line(line, language))
        && parses_cleanly(body, language)
}

fn is_code_line(line: &str, language: Language) -> bool {
    let first_word = line.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
    let ends_like_code = [';', '{', '}', ')', ']', ','].iter().any(|c| line.ends_with(*c))
        || (language == Language::Python && line.ends_with(':'));
    ends_like_code || CODE_KEYWORDS.contains(&first_word)
}

/// Statements only parse inside a function in some grammars, so a second try wraps them.
fn parses_cleanly(body: &str, language: Language) -> bool {
    let wrapped = match language {
        Language::Rust => Some(format!("fn anvil_probe() {{\n{body}\n}}\n")),
        Language::Kotlin => Some(format!("fun anvil_probe() {{\n{body}\n}}\n")),
        Language::Dart => Some(format!("void anvil_probe() {{\n{body}\n}}\n")),
        _ => None,
    };
    let as_written =
        if language == Language::Php { format!("<?php\n{body}") } else { body.to_owned() };
    std::iter::once(as_written).chain(wrapped).any(|source| {
        parse_source(language, &source).ok().flatten().is_some_and(|tree| {
            !tree.root_node().has_error() && tree.root_node().named_child_count() > 0
        })
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use anvil_core::config::AnvilConfig;

    fn rule_lines(path: &str, src: &str) -> Vec<(u32, Option<u32>)> {
        let facts =
            crate::analyze_file(Path::new(path), src, &AnvilConfig::default()).expect("parse");
        facts
            .diagnostics
            .iter()
            .filter(|d| d.rule == super::RULE)
            .map(|d| (d.line, d.end_line))
            .collect()
    }

    #[test]
    fn a_commented_out_function_is_one_finding_over_its_lines() {
        let src = "export const a = 1;\n\n// export function old(xs: number[]): number {\n//   return xs.reduce((s, x) => s + x, 0);\n// }\n";
        assert_eq!(rule_lines("src/a.ts", src), vec![(3, Some(5))]);
    }

    #[test]
    fn prose_links_labels_and_doc_examples_are_not_code() {
        let src = "// Returns the sum of the items.\n// See https://example.com/docs for details.\n// Note: callers sort first.\n/** Example: total([1, 2]); */\nexport const total = (xs: number[]) => xs.length; // trailing note\n";
        assert!(rule_lines("src/a.ts", src).is_empty(), "{:?}", rule_lines("src/a.ts", src));
    }

    #[test]
    fn statements_in_other_languages() {
        let rust = "pub fn a() -> u32 {\n    // let b = compute(1);\n    // println!(\"{b}\");\n    1\n}\n";
        assert_eq!(rule_lines("src/lib.rs", rust), vec![(2, Some(3))]);
        let py = "def a():\n    # result = compute(1)\n    # return result\n    return 1\n";
        assert_eq!(rule_lines("app/a.py", py), vec![(2, Some(3))]);
        let py_prose = "def a():\n    # compute the value first\n    return 1\n";
        assert!(rule_lines("app/a.py", py_prose).is_empty());
    }
}
