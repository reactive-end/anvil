//! The `anvil-allow(<rule>): <reason> [<ref>]` escape marker, one grammar for every rule family
//! (Tier 0 AST rules, Godot, duplication, test tampering). The reason is required; the `[<ref>]`
//! link (ticket, ADR, URL) is optional. Where the marker must sit (a real comment) is checked by
//! each caller, since only some of them have a syntax tree.

use std::sync::OnceLock;

use regex::Regex;

/// The marker as messages and docs spell it.
pub const SYNTAX: &str = "anvil-allow(<rule>): <reason> [<ref>]";

/// Escape-hatch rules a single `anvil-allow(no-escape-hatches)` covers.
pub const ESCAPE_HATCH_RULES: &[&str] = &[
    "no-ts-ignore",
    "no-ts-expect-error",
    "no-eslint-disable",
    "no-biome-ignore",
    "no-type-ignore",
    "no-noqa",
    "no-dart-ignore",
    "no-important",
    "no-suppress",
    "no-rust-allow",
    "no-unsafe",
    "no-unverified-permission",
    "no-phpstan-ignore",
    "no-psalm-suppress",
    "no-phpcs-ignore",
    "no-php-error-suppression",
];

/// Fewest non-space characters a reason needs, so `anvil-allow(x): .` does not count.
const MIN_REASON_CHARS: usize = 3;

static MARKER_RE: OnceLock<Option<Regex>> = OnceLock::new();

/// One marker with a real reason: the rule it names and the byte offset where it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllowMarker<'a> {
    pub rule: &'a str,
    pub start: usize,
}

/// Every well-formed marker in `text` (one line or comment).
pub fn find_markers(text: &str) -> Vec<AllowMarker<'_>> {
    let Some(re) = MARKER_RE
        .get_or_init(|| Regex::new(r"anvil-allow\(\s*([A-Za-z0-9_:-]+)\s*\)\s*:([^\r\n]*)").ok())
        .as_ref()
    else {
        return Vec::new();
    };
    re.captures_iter(text)
        .filter_map(|caps| {
            let (full, rule, rest) = (caps.get(0)?, caps.get(1)?, caps.get(2)?);
            has_reason(rest.as_str())
                .then_some(AllowMarker { rule: rule.as_str(), start: full.start() })
        })
        .collect()
}

/// The text after `:` minus a closing `*/` and an optional trailing `[<ref>]` holds a reason.
fn has_reason(rest: &str) -> bool {
    let mut reason = rest.trim().trim_end_matches("*/").trim_end();
    if reason.ends_with(']')
        && let Some(open) = reason.rfind('[')
    {
        reason = &reason[..open];
    }
    let chars: Vec<char> = reason.chars().filter(|c| !c.is_whitespace()).collect();
    chars.len() >= MIN_REASON_CHARS && chars.iter().any(|c| c.is_alphanumeric())
}

/// Whether a marker naming `allowed` covers the rule `expected`: the same id, `all`, the id
/// without its `no-` prefix, `comments` for the comment rules, `no-escape-hatches` for the
/// escape-hatch rules. Case-insensitive.
pub fn rule_covers(allowed: &str, expected: &str) -> bool {
    let allowed = allowed.trim().to_ascii_lowercase();
    let expected = expected.trim().to_ascii_lowercase();
    if allowed == "all" || allowed == expected {
        return true;
    }
    if expected.strip_prefix("no-").is_some_and(|short| allowed == short) {
        return true;
    }
    if matches!(expected.as_str(), "no-todo-comments" | "no-narrative-comments")
        && allowed == "comments"
    {
        return true;
    }
    allowed == "no-escape-hatches" && ESCAPE_HATCH_RULES.contains(&expected.as_str())
}

/// Whether `text` holds a well-formed marker covering `rule`.
pub fn allows(text: &str, rule: &str) -> bool {
    find_markers(text).iter().any(|marker| rule_covers(marker.rule, rule))
}

/// Whether `line` is a comment line (`//`, `#`, `/*`, or a `*` continuation) holding a marker
/// for `rule`. For callers that see raw lines or diff hunks rather than a syntax tree.
pub fn comment_line_allows(line: &str, rule: &str) -> bool {
    let trimmed = line.trim_start();
    let is_comment = ["//", "#", "/*", "*"].iter().any(|lead| trimmed.starts_with(lead));
    is_comment && allows(trimmed, rule)
}

/// The marker to suggest in a finding for `rule`.
pub fn suggestion(rule: &str) -> String {
    format!("anvil-allow({rule}): <reason> [<ref>]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reference_is_optional_and_the_reason_is_not() {
        assert!(allows("// anvil-allow(duplication): generated client", "duplication"));
        assert!(allows("// anvil-allow(duplication): generated client [ADR-7]", "duplication"));
        assert!(allows("/* anvil-allow(no-unsafe): FFI boundary [#12] */", "no-unsafe"));
        assert!(!allows("// anvil-allow(duplication):", "duplication"));
        assert!(!allows("// anvil-allow(duplication): [ADR-7]", "duplication"));
        assert!(!allows("// anvil-allow(duplication): ..", "duplication"));
        assert!(!allows("// anvil-allow duplication: generated", "duplication"));
    }

    #[test]
    fn rule_names_cover_their_aliases_and_groups() {
        assert!(rule_covers("ALL", "no-ts-ignore"));
        assert!(rule_covers("ts-ignore", "no-ts-ignore"));
        assert!(rule_covers("comments", "no-todo-comments"));
        assert!(rule_covers("no-escape-hatches", "no-eslint-disable"));
        assert!(!rule_covers("no-escape-hatches", "duplication"));
        assert!(!rule_covers("duplication", "no-test-tampering"));
    }

    #[test]
    fn line_checks_need_a_comment_and_report_where_markers_start() {
        assert!(comment_line_allows(
            "    # anvil-allow(no-test-tampering): flaky upstream",
            "no-test-tampering"
        ));
        assert!(comment_line_allows(" * anvil-allow(all): vendored file", "duplication"));
        assert!(!comment_line_allows(
            "let s = \"anvil-allow(all): not a comment\";",
            "duplication"
        ));
        let markers = find_markers("x // anvil-allow(a): one reason anvil-allow(b): another");
        assert_eq!(markers.iter().map(|m| m.rule).collect::<Vec<_>>(), ["a"]);
        assert_eq!(markers[0].start, 5);
        assert_eq!(suggestion("duplication"), "anvil-allow(duplication): <reason> [<ref>]");
    }
}
