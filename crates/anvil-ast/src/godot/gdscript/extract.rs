//! Symbol, edge, preload, and signal-connection extraction from scanned lines.

use super::*;

pub(super) fn extract_all(ctx: &mut GdContext<'_>) {
    let mut inner_class: Option<(String, usize)> = None;
    let mut active_func: Option<(String, u32)> = None;
    let mut prev_has_export = false;

    for (idx, line) in ctx.lines.iter().enumerate() {
        if line.starts_in_str {
            continue;
        }
        let indent = leading_indent_level(line.raw);
        if let Some((_, cls_indent)) = &inner_class
            && !line.code.trim().is_empty()
            && indent <= *cls_indent
        {
            inner_class = None;
        }
        if let Some((_, func_end)) = &active_func
            && line.line > *func_end
        {
            active_func = None;
        }

        let trimmed = line.code.trim();
        if trimmed.is_empty() {
            continue;
        }

        extract_line_decls(
            ctx,
            idx,
            trimmed,
            indent,
            &mut inner_class,
            &mut active_func,
            &mut prev_has_export,
        );
        let source_sym = active_func.as_ref().map(|(n, _)| n.clone());
        extract_preloads(ctx, line, source_sym.as_deref());
        extract_connects(ctx, line, source_sym.as_deref());
    }
}

/// Records a function, or a method when it sits inside an inner class; returns its name and end.
pub(super) fn push_gd_func(
    ctx: &mut GdContext<'_>,
    idx: usize,
    indent: usize,
    func_name: String,
    inner_class: Option<&(String, usize)>,
) -> (String, u32) {
    let line_no = ctx.lines[idx].line;
    let end_line = compute_block_end_line(ctx.lines, idx, indent);
    let (kind, qualified) = match inner_class {
        Some((cls, _)) if indent > 0 => (SymbolKind::Method, format!("{cls}.{func_name}")),
        _ => (SymbolKind::Function, func_name.clone()),
    };
    let exported = !func_name.starts_with('_');
    push_gd_symbol(ctx, func_name, qualified.clone(), kind, (line_no, end_line), exported);
    (qualified, end_line)
}

pub(super) fn extract_line_decls(
    ctx: &mut GdContext<'_>,
    idx: usize,
    trimmed: &str,
    indent: usize,
    inner_class: &mut Option<(String, usize)>,
    active_func: &mut Option<(String, u32)>,
    prev_has_export: &mut bool,
) {
    let line = &ctx.lines[idx];
    if let Some(target) = extract_extends_target(line.raw_code) {
        ctx.edges.push(EdgeRef {
            source_file: ctx.file.to_owned(),
            source_symbol: None,
            target_path_or_symbol: target,
            kind: EdgeKind::Extends,
            line: line.line,
        });
    } else if let Some(name) = extract_after_kw(trimmed, "class_name") {
        push_gd_symbol(ctx, name.clone(), name, SymbolKind::Class, (line.line, line.line), true);
    } else if let Some(name) = extract_after_kw(trimmed, "class") {
        let end_line = compute_block_end_line(ctx.lines, idx, indent);
        push_gd_symbol(
            ctx,
            name.clone(),
            name.clone(),
            SymbolKind::Class,
            (line.line, end_line),
            !name.starts_with('_'),
        );
        *inner_class = Some((name, indent));
    } else if let Some(name) = extract_after_kw(trimmed, "signal") {
        push_gd_symbol(ctx, name.clone(), name, SymbolKind::Variable, (line.line, line.line), true);
    } else if let Some(func_name) = extract_func_name(trimmed) {
        *active_func = Some(push_gd_func(ctx, idx, indent, func_name, inner_class.as_ref()));
    } else if let Some(var_name) = extract_export_var_name(trimmed, *prev_has_export) {
        push_gd_symbol(
            ctx,
            var_name.clone(),
            var_name,
            SymbolKind::Variable,
            (line.line, line.line),
            true,
        );
    }

    *prev_has_export = trimmed.starts_with("@export");
}

pub(super) fn push_gd_symbol(
    ctx: &mut GdContext<'_>,
    name: String,
    qualified_name: String,
    kind: SymbolKind,
    span: (u32, u32),
    exported: bool,
) {
    if name.is_empty() {
        return;
    }
    ctx.symbols.push(SymbolDef {
        name,
        qualified_name,
        kind,
        file: ctx.file.to_owned(),
        line: span.0,
        end_line: span.1.max(span.0),
        signature: None,
        exported,
    });
}

pub(super) fn extract_extends_target(raw_code: &str) -> Option<String> {
    let trimmed = raw_code.trim();
    let rest = trimmed.strip_prefix("extends")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let raw_target = rest.trim();
    let unquoted = ExtractState::unquote(raw_target);
    (!unquoted.is_empty()).then(|| unquoted.to_owned())
}

pub(super) fn extract_after_kw(trimmed: &str, kw: &str) -> Option<String> {
    let rest = trimmed.strip_prefix(kw)?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    read_ident(rest.trim_start())
}

pub(super) fn extract_func_name(trimmed: &str) -> Option<String> {
    let stmt = strip_gd_prefixes(trimmed);
    let rest = stmt.strip_prefix("func")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let after = rest.trim_start();
    let name = read_ident(after)?;
    after[name.len()..].trim_start().starts_with('(').then_some(name)
}

pub(super) fn extract_export_var_name(trimmed: &str, prev_has_export: bool) -> Option<String> {
    let has_export = trimmed.starts_with("@export") || prev_has_export;
    if !has_export {
        return None;
    }
    let stmt = strip_gd_prefixes(trimmed);
    let rest = stmt.strip_prefix("var")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    read_ident(rest.trim_start())
}

pub(super) fn read_ident(s: &str) -> Option<String> {
    let len = s.bytes().take_while(|&b| is_ident_char(b)).count();
    (len > 0).then(|| s[..len].to_owned())
}

pub(super) fn strip_gd_prefixes(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        if let Some(after_at) = s.strip_prefix('@') {
            let ident_len = after_at.bytes().take_while(|&b| is_ident_char(b)).count();
            if ident_len == 0 {
                return s;
            }
            let mut rest = &after_at[ident_len..];
            if rest.starts_with('(')
                && let Some(close_idx) = find_matching_paren(rest)
            {
                rest = &rest[close_idx + 1..];
            }
            s = rest;
            continue;
        }
        if let Some(after_static) = s.strip_prefix("static")
            && after_static.starts_with(char::is_whitespace)
        {
            s = after_static;
            continue;
        }
        return s;
    }
}

pub(super) fn find_matching_paren(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, b) in s.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn leading_indent_level(raw: &str) -> usize {
    let mut tabs = 0usize;
    let mut spaces = 0usize;
    for b in raw.bytes() {
        match b {
            b'\t' => tabs += 1,
            b' ' => spaces += 1,
            _ => break,
        }
    }
    tabs * 4 + spaces
}

pub(super) fn compute_block_end_line(
    lines: &[GdLine<'_>],
    start_idx: usize,
    header_indent: usize,
) -> u32 {
    let start_line = lines[start_idx].line;
    let mut paren_depth = paren_delta(&lines[start_idx].code);
    let mut last_body_line = start_line;

    for line in &lines[start_idx + 1..] {
        if line.starts_in_str {
            last_body_line = line.line;
            continue;
        }
        let trimmed = line.code.trim();
        if paren_depth > 0 {
            paren_depth = (paren_depth + paren_delta(&line.code)).max(0);
            if !trimmed.is_empty() {
                last_body_line = line.line;
            }
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        if leading_indent_level(line.raw) <= header_indent {
            break;
        }
        last_body_line = line.line;
    }
    last_body_line
}

pub(super) fn paren_delta(code: &str) -> isize {
    code.bytes().fold(0isize, |acc, b| match b {
        b'(' => acc + 1,
        b')' => acc - 1,
        _ => acc,
    })
}

pub(super) fn extract_preloads(
    ctx: &mut GdContext<'_>,
    line: &GdLine<'_>,
    source_sym: Option<&str>,
) {
    let Some(re) = PRELOAD_RE
        .get_or_init(|| Regex::new(r#"\b(?:preload|load)\s*\(\s*["']([^"']+)["']\s*\)"#).ok())
        .as_ref()
    else {
        return;
    };
    for caps in re.captures_iter(line.raw_code) {
        let Some(full) = caps.get(0) else { continue };
        let Some(target) = caps.get(1) else { continue };
        if is_inside_outer_string(&line.code, full.start()) {
            continue;
        }
        ctx.edges.push(EdgeRef {
            source_file: ctx.file.to_owned(),
            source_symbol: source_sym.map(str::to_owned),
            target_path_or_symbol: target.as_str().to_owned(),
            kind: EdgeKind::Imports,
            line: line.line,
        });
    }
}

pub(super) fn extract_connects(
    ctx: &mut GdContext<'_>,
    line: &GdLine<'_>,
    source_sym: Option<&str>,
) {
    let Some(re) = CONNECT_RE.get_or_init(|| Regex::new(r"\.connect\s*\(([^)]+)\)").ok()).as_ref()
    else {
        return;
    };
    for caps in re.captures_iter(line.raw_code) {
        let Some(full) = caps.get(0) else { continue };
        let Some(args) = caps.get(1) else { continue };
        if is_inside_outer_string(&line.code, full.start()) {
            continue;
        }
        if let Some(target) = parse_connect_target(args.as_str())
            && let Some(clean) = ExtractState::sanitize_call_target(target)
        {
            ctx.edges.push(EdgeRef {
                source_file: ctx.file.to_owned(),
                source_symbol: source_sym.map(str::to_owned),
                target_path_or_symbol: clean,
                kind: EdgeKind::Calls,
                line: line.line,
            });
        }
    }
}

pub(super) fn parse_connect_target(args: &str) -> Option<String> {
    let parts: Vec<&str> = args.split(',').map(str::trim).collect();
    if parts.is_empty() || parts[0].is_empty() {
        return None;
    }
    if parts.len() >= 3 && (parts[0].starts_with('"') || parts[0].starts_with('\'')) {
        return Some(ExtractState::unquote(parts[2]).to_owned());
    }
    let first = parts[0];
    if let Some(inner) = first.strip_prefix("Callable(") {
        let method = parts.get(1).copied().unwrap_or(inner).trim_end_matches(')');
        return Some(ExtractState::unquote(method).to_owned());
    }
    let base = first.split(".bind(").next().unwrap_or(first).trim();
    Some(ExtractState::unquote(base).to_owned())
}

pub(super) fn is_inside_outer_string(masked_code: &str, byte_idx: usize) -> bool {
    let prefix = masked_code.get(..byte_idx).unwrap_or(masked_code);
    let mut in_dq = false;
    let mut in_sq = false;
    for b in prefix.bytes() {
        match b {
            b'"' if !in_sq => in_dq = !in_dq,
            b'\'' if !in_dq => in_sq = !in_sq,
            _ => {}
        }
    }
    in_dq || in_sq
}
