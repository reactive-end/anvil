//! Local cognitive-complexity scoring: function blocks, branches, and logical operators.

use super::*;

pub(super) fn collect_fn_blocks(
    lines: &[&str],
    is_indent_lang: bool,
    is_rust: bool,
) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    let mut idx = 0usize;
    while idx < lines.len() {
        let Some(name) = match_fn_header(lines[idx]) else {
            idx += 1;
            continue;
        };
        let end_idx = if is_indent_lang {
            find_indent_block_end(lines, idx)
        } else {
            find_brace_block_end(lines, idx, is_rust)
        };
        if end_idx > idx {
            out.push((name, idx, end_idx));
            idx = end_idx + 1;
        } else {
            idx += 1;
        }
    }
    out
}

pub(super) fn match_fn_header(line: &str) -> Option<String> {
    static FN_RE: OnceLock<Regex> = OnceLock::new();
    static ARROW_RE: OnceLock<Regex> = OnceLock::new();
    static METHOD_RE: OnceLock<Regex> = OnceLock::new();
    let fn_re = FN_RE.get_or_init(|| {
        Regex::new(r"^\s*(?:pub(?:\([^)]*\))?\s+|export\s+|private\s+|protected\s+|public\s+|static\s+|async\s+|override\s+)*(?:fn|function|fun|def|func)\s+([A-Za-z_][A-Za-z0-9_]*)")
            .expect("valid fn regex")
    });
    if let Some(name) = fn_re.captures(line).and_then(|c| c.get(1)) {
        return Some(name.as_str().to_owned());
    }
    let arrow_re = ARROW_RE.get_or_init(|| {
        Regex::new(r"^\s*(?:export\s+)?(?:const|let|var)\s+([A-Za-z_][A-Za-z0-9_]*)\s*(?::[^=]+)?=\s*(?:async\s+)?(?:\([^)]*\)|[A-Za-z_][A-Za-z0-9_]*)\s*(?::[^=]+)?=>")
            .expect("valid arrow regex")
    });
    if let Some(name) = arrow_re.captures(line).and_then(|c| c.get(1)) {
        return Some(name.as_str().to_owned());
    }
    let method_re = METHOD_RE.get_or_init(|| {
        Regex::new(r"^\s*(?:public|private|protected|static|async|override)\s+(?:(?:public|private|protected|static|async|override)\s+)*([A-Za-z_][A-Za-z0-9_]*)\s*\([^;]*\)\s*(?::[^{;]+)?\{")
            .expect("valid method regex")
    });
    let cand = method_re.captures(line).and_then(|c| c.get(1))?.as_str();
    (!matches!(cand, "if" | "for" | "while" | "switch" | "catch" | "else" | "match" | "return"))
        .then(|| cand.to_owned())
}

pub(super) fn find_brace_block_end(lines: &[&str], start: usize, is_rust: bool) -> usize {
    let mut depth = 0i32;
    let mut opened = false;
    let mut in_block_comment = false;
    for (offset, line) in lines[start..].iter().enumerate() {
        let code = strip_strings_and_comments(line, &mut in_block_comment, false, is_rust);
        for ch in code.chars() {
            if ch == '{' {
                depth += 1;
                opened = true;
            } else if ch == '}' {
                depth -= 1;
            }
        }
        if opened && depth <= 0 {
            return start + offset;
        }
    }
    start
}

pub(super) fn find_indent_block_end(lines: &[&str], start: usize) -> usize {
    let base_indent = leading_indent_cols(lines[start]);
    let mut last = start;
    for (offset, line) in lines[start + 1..].iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = leading_indent_cols(line);
        if indent <= base_indent {
            return last;
        }
        last = start + 1 + offset;
    }
    last
}

pub(super) fn score_block_complexity(lines: &[&str], is_indent_lang: bool, is_rust: bool) -> usize {
    if is_indent_lang {
        return score_indent_complexity(lines);
    }
    score_brace_complexity(lines, is_rust)
}

pub(super) fn score_brace_complexity(lines: &[&str], is_rust: bool) -> usize {
    let mut total = 0usize;
    let mut brace_depth = 0i32;
    let mut nesting_depths: Vec<i32> = Vec::new();
    let mut in_block_comment = false;
    for line in lines.iter().skip(1) {
        let code = strip_strings_and_comments(line, &mut in_block_comment, false, is_rust);
        let t = code.trim();
        if t.is_empty() {
            continue;
        }
        let nesting = nesting_depths.len();
        let has_branch = has_branch_keyword(t);
        if has_branch {
            total += 1 + nesting;
        }
        total += count_logical_ops(t);
        if has_ternary_op(t, is_rust) {
            total += 1 + nesting;
        }
        brace_depth += count_char(t, '{') - count_char(t, '}');
        while nesting_depths.last().is_some_and(|&d| brace_depth < d) {
            nesting_depths.pop();
        }
        if has_branch && t.contains('{') {
            nesting_depths.push(brace_depth);
        }
    }
    total
}

pub(super) fn has_ternary_op(trimmed: &str, is_rust: bool) -> bool {
    if is_rust {
        return false;
    }
    let bytes = trimmed.as_bytes();
    let Some(q_idx) = bytes.iter().enumerate().position(|(i, &b)| {
        if b != b'?' {
            return false;
        }
        let prev = i.checked_sub(1).and_then(|p| bytes.get(p).copied());
        let next = bytes.get(i + 1).copied();
        prev != Some(b'?') && !matches!(next, Some(b'?' | b'.' | b':'))
    }) else {
        return false;
    };
    let tail = &bytes[q_idx + 1..];
    tail.iter().enumerate().any(|(i, &b)| {
        b == b':'
            && i.checked_sub(1).and_then(|p| tail.get(p).copied()) != Some(b':')
            && tail.get(i + 1).copied() != Some(b':')
    })
}

pub(super) fn score_indent_complexity(lines: &[&str]) -> usize {
    let mut total = 0usize;
    let mut indent_stack: Vec<usize> = Vec::new();
    let mut dummy_comment = false;
    for line in lines.iter().skip(1) {
        let code = strip_strings_and_comments(line, &mut dummy_comment, true, false);
        let t = code.trim();
        if t.is_empty() {
            continue;
        }
        let cur_indent = leading_indent_cols(line);
        while indent_stack.last().is_some_and(|&d| cur_indent <= d) {
            indent_stack.pop();
        }
        let nesting = indent_stack.len();
        let has_branch =
            has_branch_keyword(t) || t.starts_with("except ") || t.starts_with("except:");
        if has_branch {
            total += 1 + nesting;
            indent_stack.push(cur_indent);
        }
        total += count_logical_ops(t) + count_word_ops(t, "and") + count_word_ops(t, "or");
    }
    total
}

pub(super) fn strip_strings_and_comments(
    line: &str,
    in_block_comment: &mut bool,
    hash_comments: bool,
    is_rust: bool,
) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(chars.len());
    let mut i = 0usize;
    let mut quote: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if *in_block_comment {
            let ended = c == '*' && next == Some('/');
            *in_block_comment = !ended;
            i += if ended { 2 } else { 1 };
            continue;
        }
        if let Some(q) = quote {
            i += advance_quoted(c, q, &mut quote);
            continue;
        }
        if (c == '/' && next == Some('/')) || (hash_comments && c == '#') {
            break;
        }
        if c == '/' && next == Some('*') {
            *in_block_comment = true;
            i += 2;
            continue;
        }
        if c == '\'' && is_rust {
            if let Some(next_i) = skip_rust_char_literal(&chars, i) {
                out.push(' ');
                i = next_i;
                continue;
            }
            out.push(c);
            i += 1;
            continue;
        }
        if matches!(c, '"' | '\'' | '`') {
            quote = Some(c);
            out.push(' ');
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

pub(super) fn advance_quoted(c: char, active: char, quote: &mut Option<char>) -> usize {
    if c == '\\' {
        return 2;
    }
    if c == active {
        *quote = None;
    }
    1
}

pub(super) fn skip_rust_char_literal(chars: &[char], start: usize) -> Option<usize> {
    if chars.get(start + 1) == Some(&'\\') {
        let limit = (start + 14).min(chars.len());
        for (idx, &ch) in chars.iter().enumerate().take(limit).skip(start + 3) {
            if ch == '\'' {
                return Some(idx + 1);
            }
            if matches!(ch, '\n' | '\r' | ' ' | ';') {
                break;
            }
        }
        return None;
    }
    (chars.get(start + 2) == Some(&'\'') && chars.get(start + 1) != Some(&'\''))
        .then_some(start + 3)
}

pub(super) fn leading_indent_cols(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

pub(super) fn count_word_ops(line: &str, kw: &str) -> usize {
    line.match_indices(kw)
        .filter(|&(idx, _)| {
            let prev_ok = line[..idx]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
            let next_ok = line[idx + kw.len()..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
            prev_ok && next_ok
        })
        .count()
}

pub(super) fn has_branch_keyword(trimmed: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "if ",
        "if(",
        "else if",
        "elif ",
        "for ",
        "for(",
        "while ",
        "while(",
        "match ",
        "switch ",
        "switch(",
        "catch ",
        "catch(",
        "} else if",
    ];
    PREFIXES.iter().any(|p| trimmed.starts_with(p))
}

pub(super) fn count_logical_ops(line: &str) -> usize {
    line.matches("&&").count() + line.matches("||").count()
}

pub(super) fn count_char(s: &str, ch: char) -> i32 {
    i32::try_from(s.chars().filter(|&c| c == ch).count()).unwrap_or(0)
}
