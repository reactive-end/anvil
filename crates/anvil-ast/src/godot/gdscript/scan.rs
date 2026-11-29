//! Line scanner: splits GDScript into code and comment parts, masking string literals.

use super::*;

pub(super) fn scan_gd_lines(source: &str) -> Vec<GdLine<'_>> {
    let mut result = Vec::new();
    let mut in_triple: Option<u8> = None;

    for (idx, raw_line) in source.split('\n').enumerate() {
        let raw = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let starts_in_str = in_triple.is_some();
        let (raw_code, code, comment) = scan_single_line(raw, &mut in_triple);
        result.push(GdLine { line: idx as u32 + 1, raw, raw_code, code, comment, starts_in_str });
    }
    result
}

pub(super) fn scan_single_line<'a>(
    raw: &'a str,
    in_triple: &mut Option<u8>,
) -> (&'a str, String, Option<&'a str>) {
    let bytes = raw.as_bytes();
    let mut code = String::with_capacity(raw.len());
    let mut i = 0usize;

    while i < bytes.len() {
        if let Some(q) = *in_triple {
            i = advance_triple_str(bytes, i, q, in_triple, &mut code);
            continue;
        }
        if bytes[i] == b'#' {
            return (&raw[..i], code, Some(&raw[i..]));
        }
        if is_triple_quote(bytes, i) {
            let q = bytes[i];
            code.push_str(&raw[i..i + 3]);
            *in_triple = Some(q);
            i += 3;
            continue;
        }
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = advance_single_str(raw, bytes, i, &mut code);
            continue;
        }
        let ch = raw[i..].chars().next().unwrap_or(' ');
        code.push(ch);
        i += ch.len_utf8();
    }
    (raw, code, None)
}

pub(super) fn is_triple_quote(bytes: &[u8], i: usize) -> bool {
    i + 2 < bytes.len()
        && (bytes[i] == b'"' || bytes[i] == b'\'')
        && bytes[i + 1] == bytes[i]
        && bytes[i + 2] == bytes[i]
}

pub(super) fn advance_triple_str(
    bytes: &[u8],
    mut i: usize,
    q: u8,
    in_triple: &mut Option<u8>,
    code: &mut String,
) -> usize {
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            code.push_str("  ");
            i += 2;
            continue;
        }
        if i + 2 < bytes.len() && bytes[i] == q && bytes[i + 1] == q && bytes[i + 2] == q {
            code.push_str(if q == b'"' { "\"\"\"" } else { "'''" });
            *in_triple = None;
            return i + 3;
        }
        code.push(' ');
        i += 1;
    }
    i
}

pub(super) fn advance_single_str(
    raw: &str,
    bytes: &[u8],
    mut i: usize,
    code: &mut String,
) -> usize {
    let q = bytes[i];
    code.push(q as char);
    i += 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            // The escaped character may be multibyte (`"\é"`): skip all of it, never half.
            let escaped = raw[i + 1..].chars().next().map_or(1, char::len_utf8);
            for _ in 0..=escaped {
                code.push(' ');
            }
            i += 1 + escaped;
            continue;
        }
        if bytes[i] == q {
            code.push(q as char);
            return i + 1;
        }
        let ch = raw[i..].chars().next().unwrap_or(' ');
        for _ in 0..ch.len_utf8() {
            code.push(' ');
        }
        i += ch.len_utf8();
    }
    i
}

pub(super) fn detects_character_body(lines: &[GdLine<'_>]) -> bool {
    lines.iter().any(|l| {
        if l.starts_in_str {
            return false;
        }
        let trimmed = l.code.trim();
        matches!(
            trimmed.strip_prefix("extends").map(str::trim),
            Some("CharacterBody2D" | "CharacterBody3D")
        )
    })
}
