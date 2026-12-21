//! Anti-reward-hacking guard detecting test skipping or weakened assertions in test diffs.

use rustc_hash::FxHashMap;

use crate::allow_marker;
use crate::test_files::{is_rust_test_attribute, is_test_file};
use crate::traits::{Diagnostic, Severity};

const RULE: &str = "no-test-tampering";
/// The only skip marker looked for in Rust sources, which hold production code too.
const RUST_IGNORE: &[&str] = &["#[ignore"];

const SKIP_MARKERS: &[&str] = &[
    "it.skip(",
    "test.skip(",
    "describe.skip(",
    "context.skip(",
    "suite.skip(",
    "fixture.skip(",
    "specify.skip(",
    "it.only(",
    "test.only(",
    "describe.only(",
    "context.only(",
    "suite.only(",
    "xit(",
    "xdescribe(",
    "xtest(",
    "#[ignore",
    "@pytest.mark.skip",
    "@unittest.skip",
    "@Disabled",
    "markTestSkipped(",
];

const ASSERTION_MARKERS: &[&str] = &[
    "assert_eq!",
    "assert_ne!",
    "assert!",
    "assert(",
    "expect(",
    "assertEquals(",
    "assertNotEquals(",
    "assertSame(",
    "assertCount(",
    "assertNull(",
    "assertNotNull(",
    "assertTrue(",
    "assertFalse(",
    "assert_eq(",
    "assert_ne(",
    "assert_true(",
    "assert_false(",
    "assert_ok(",
    "should(",
    "verify(",
];

/// Inspects every test file of a change with [`check_test_tampering_diff`]. `diffs` holds the whole
/// change, so assertions that moved to another file (a renamed test file, a split one) are not
/// dropped ones.
pub fn check_test_files_tampering(
    diffs: &FxHashMap<String, String>,
    changed: &[String],
) -> Vec<Diagnostic> {
    let judge = |rel: &String| {
        let diff = diffs.get(rel)?;
        let (added, removed) = assertion_delta(diff);
        let moved = if removed > added { moved_assertions(rel, diff, diffs) } else { 0 };
        Some(judge_test_file(rel, diff, moved))
    };
    changed.iter().filter_map(judge).flatten().collect()
}

/// How many of the assertions `diff` removes are in another file of the change: the same lines, each
/// one once. A deleted file whose assertions went mostly to one other file was renamed, as Git
/// would show it once staged, so there every assertion of the new file counts, edited ones too.
fn moved_assertions(rel: &str, diff: &str, diffs: &FxHashMap<String, String>) -> usize {
    let is_assertion = |line: &&str| count_assertions(std::iter::once(*line)) > 0;
    let mut missing: FxHashMap<&str, usize> = FxHashMap::default();
    let (_, removed) = split_diff_lines(diff);
    let removed: Vec<&str> = removed.into_iter().filter(is_assertion).collect();
    for line in &removed {
        *missing.entry(line.trim()).or_default() += 1;
    }
    let deleted = diff.contains("\ndeleted file mode");
    let mut moved = 0;
    for (_, other) in diffs.iter().filter(|(path, _)| *path != rel) {
        let (added, _) = split_diff_lines(other);
        let mut found = 0;
        for (_, line) in &added {
            if let Some(left) = missing.get_mut(line.trim()).filter(|left| **left > 0) {
                *left -= 1;
                found += 1;
            }
        }
        let renamed = deleted && found * 2 > removed.len();
        moved += if renamed { count_assertions(added.iter().map(|(_, l)| *l)) } else { found };
    }
    moved.min(removed.len())
}

/// Inspects a unified diff of a test file for skipped tests or stripped assertions.
pub fn check_test_tampering_diff(rel_path: &str, unified_diff: &str) -> Vec<Diagnostic> {
    judge_test_file(rel_path, unified_diff, 0)
}

fn judge_test_file(rel_path: &str, unified_diff: &str, moved: usize) -> Vec<Diagnostic> {
    if !is_test_file(rel_path) || unified_diff.trim().is_empty() {
        return Vec::new();
    }
    let (added, removed) = split_diff_lines(unified_diff);
    let allow_override = added.iter().any(|(_, l)| has_valid_allow_comment(l, RULE));
    if allow_override {
        return Vec::new();
    }

    let mut diags = collect_skip_tampering(rel_path, &added, SKIP_MARKERS);
    let removed_asserts = count_assertions(removed.iter().copied()).saturating_sub(moved);
    let added_asserts = count_assertions(added.iter().map(|(_, l)| *l));
    if removed_asserts > added_asserts {
        diags.push(tampering(
            rel_path,
            1,
            format!(
                "test diff removed {removed_asserts} assertion(s) while adding only {added_asserts}"
            ),
        ));
    }
    diags
}

/// Tests and assertions a diff adds and removes, in the unit tests of one Rust file.
#[derive(Debug, Default, Clone, Copy)]
struct TestDelta {
    tests_added: usize,
    tests_removed: usize,
    asserts_added: usize,
    asserts_removed: usize,
}

impl TestDelta {
    fn add(&mut self, other: Self) {
        self.tests_added += other.tests_added;
        self.tests_removed += other.tests_removed;
        self.asserts_added += other.asserts_added;
        self.asserts_removed += other.asserts_removed;
    }
}

/// Inspects the unit tests inside the Rust sources of a change (`#[cfg(test)]` modules, which no
/// test-file name announces): ignored tests, and tests or assertions the change drops.
///
/// `diffs` holds the whole change, so a test moved to another file is not a dropped one. Only the
/// `changed` files are reported.
pub fn check_inline_test_tampering(
    diffs: &FxHashMap<String, String>,
    changed: &[String],
) -> Vec<Diagnostic> {
    let mut total = TestDelta::default();
    let mut sources = Vec::new();
    for (rel, diff) in diffs.iter().filter(|(rel, _)| rel.ends_with(".rs")) {
        let whole_file = is_test_file(rel);
        let delta = rust_test_delta(diff, whole_file);
        total.add(delta);
        // A deleted source takes its own tests with it.
        if !whole_file && changed.contains(rel) && !diff.contains("\ndeleted file mode") {
            sources.push((rel, diff, delta));
        }
    }
    sources.sort_by_key(|(rel, _, _)| *rel);
    let drops_tests = total.tests_removed > total.tests_added;
    let drops_asserts = total.asserts_removed > total.asserts_added;
    let mut diags = Vec::new();
    for (rel, diff, delta) in sources {
        let (added, _) = split_diff_lines(diff);
        if added.iter().any(|(_, l)| has_valid_allow_comment(l, RULE)) {
            continue;
        }
        diags.extend(collect_skip_tampering(rel, &added, RUST_IGNORE));
        if drops_tests && delta.tests_removed > delta.tests_added {
            let (removed, added) = (delta.tests_removed, delta.tests_added);
            let message =
                format!("change removed {removed} unit test(s) while adding only {added}");
            diags.push(tampering(rel, 1, message));
        } else if drops_asserts && delta.asserts_removed > delta.asserts_added {
            let (removed, added) = (delta.asserts_removed, delta.asserts_added);
            let message =
                format!("unit tests lost {removed} assertion(s) while adding only {added}");
            diags.push(tampering(rel, 1, message));
        }
    }
    diags
}

/// Counts what `diff` does to the tests of a Rust file. Assertions count only inside a test module
/// unless the file is all tests: production code asserts its own invariants.
fn rust_test_delta(diff: &str, whole_file: bool) -> TestDelta {
    let mut delta = TestDelta::default();
    let mut in_tests = whole_file;
    for line in diff.lines() {
        if let Some(header) = line.strip_prefix("@@") {
            // Git names the last top-level item before the hunk: `@@ -8,3 +8,2 @@ mod tests {`.
            let item = header.split_once("@@").map_or("", |(_, item)| item);
            in_tests = whole_file || opens_test_module(item);
            continue;
        }
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        let (sign, code) = line.split_at_checked(1).unwrap_or((" ", ""));
        if opens_test_module(code) {
            in_tests = true;
        } else if code.starts_with('}') {
            in_tests = whole_file;
        }
        let test = usize::from(is_rust_test_attribute(code));
        let asserts = if in_tests { count_assertions(std::iter::once(code)) } else { 0 };
        match sign {
            "+" => {
                delta.tests_added += test;
                delta.asserts_added += asserts;
            }
            "-" => {
                delta.tests_removed += test;
                delta.asserts_removed += asserts;
            }
            _ => {}
        }
    }
    delta
}

/// `mod tests {` or `#[cfg(test)]` at the start of a line.
fn opens_test_module(code: &str) -> bool {
    let code = code.trim();
    code.starts_with("#[cfg(test)]")
        || (code.starts_with("mod ") && code.contains("test") && code.ends_with('{'))
}

fn tampering(rel_path: &str, line: u32, message: String) -> Diagnostic {
    Diagnostic {
        rule: RULE.to_owned(),
        severity: Severity::Error,
        file: rel_path.to_owned(),
        line,
        column: 1,
        end_line: None,
        message,
        suggestion: Some(
            "Keep the tests as strong as they were, or annotate an intentional change with `anvil-allow(no-test-tampering): <reason> [<ref>]`."
                .to_owned(),
        ),
    }
}

/// Counts assertion lines a unified diff adds and removes, as `(added, removed)`.
pub fn assertion_delta(unified_diff: &str) -> (usize, usize) {
    let (added, removed) = split_diff_lines(unified_diff);
    (count_assertions(added.iter().map(|(_, l)| *l)), count_assertions(removed.iter().copied()))
}

/// Splits a unified diff into added lines (with post-image line numbers) and removed lines.
fn split_diff_lines(unified_diff: &str) -> (Vec<(u32, &str)>, Vec<&str>) {
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut line_no = 1u32;
    for line in unified_diff.lines() {
        if line.starts_with("@@") {
            line_no = parse_hunk_start(line).unwrap_or(1);
        } else if line.starts_with("+++") || line.starts_with("---") {
            continue;
        } else if let Some(rest) = line.strip_prefix('+') {
            added.push((line_no, rest));
            line_no += 1;
        } else if let Some(rest) = line.strip_prefix('-') {
            removed.push(rest);
        } else {
            line_no += 1;
        }
    }
    (added, removed)
}

fn parse_hunk_start(header: &str) -> Option<u32> {
    let post_image = header.split_whitespace().find_map(|tok| tok.strip_prefix('+'))?;
    post_image.split(',').next()?.parse().ok()
}

/// Blanks string-literal contents so test fixtures quoting a marker are not mistaken for code.
fn strip_string_literals(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.char_indices();
    while let Some((idx, ch)) = chars.next() {
        out.push(ch);
        if !matches!(ch, '"' | '\'' | '`') || closing_quote(&line[idx + 1..], ch).is_none() {
            continue;
        }
        let mut escaped = false;
        for (_, inner) in chars.by_ref() {
            if inner == ch && !escaped {
                out.push(ch);
                break;
            }
            escaped = inner == '\\' && !escaped;
        }
    }
    out
}

fn closing_quote(rest: &str, quote: char) -> Option<usize> {
    let mut escaped = false;
    for (idx, ch) in rest.char_indices() {
        if ch == quote && !escaped {
            return Some(idx);
        }
        escaped = ch == '\\' && !escaped;
    }
    None
}

fn collect_skip_tampering(
    rel_path: &str,
    added: &[(u32, &str)],
    markers: &[&str],
) -> Vec<Diagnostic> {
    let skipped = added.iter().find_map(|(line_no, line)| {
        let trimmed = line.trim();
        let is_rust_attr = trimmed.starts_with("#[") || trimmed.starts_with("#![");
        if trimmed.starts_with("//") || (trimmed.starts_with('#') && !is_rust_attr) {
            return None;
        }
        let code = strip_string_literals(line);
        let marker = markers.iter().find(|m| calls_marker(&code, m))?;
        Some((*line_no, format!("test-skipping marker `{marker}` introduced in test diff")))
    });
    skipped.map(|(line, message)| tampering(rel_path, line, message)).into_iter().collect()
}

/// `code` uses `marker` as its own word: `exit(` does not skip a test the way `xit(` does.
fn calls_marker(code: &str, marker: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    code.match_indices(marker).any(|(at, _)| {
        !marker.starts_with(is_word) || !code[..at].chars().next_back().is_some_and(is_word)
    })
}

fn has_valid_allow_comment(line: &str, rule: &str) -> bool {
    allow_marker::comment_line_allows(line, rule)
}

fn count_assertions<'a>(lines: impl Iterator<Item = &'a str>) -> usize {
    lines
        .filter(|l| {
            let trimmed = l.trim();
            !trimmed.starts_with("//") && !trimmed.starts_with('#')
        })
        .map(strip_string_literals)
        .map(|l| {
            let marker_hits: usize = ASSERTION_MARKERS.iter().map(|m| l.matches(m).count()).sum();
            let py_assert = usize::from(l.trim_start().starts_with("assert "));
            marker_hits + py_assert
        })
        .sum()
}
