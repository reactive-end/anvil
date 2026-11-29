//! Static typing rules: typed variables, parameters, and return types.

use super::*;

pub(super) fn check_var_type_annotation(
    ctx: &mut GdContext<'_>,
    line: u32,
    col: u32,
    var_name: &str,
    rest_raw: &str,
) {
    let rest = rest_raw.trim_start();
    if let Some(after_inferred) = rest.strip_prefix(":=") {
        let rhs = after_inferred.trim_start();
        let is_null = rhs
            .strip_prefix("null")
            .is_some_and(|tail| tail.is_empty() || !is_ident_char(tail.as_bytes()[0]));
        if is_null {
            push_typing_diag(
                ctx,
                line,
                col,
                format!("Cannot infer static type for `{var_name}` from `:= null`"),
                "Annotate explicitly, e.g. `var name: Node = null`",
            );
        }
        return;
    }
    if let Some(after_colon) = rest.strip_prefix(':') {
        let type_part = after_colon.split('=').next().unwrap_or("").trim();
        if type_part.is_empty() {
            push_typing_diag(
                ctx,
                line,
                col,
                format!("Variable `{var_name}` has an empty type annotation"),
                "Specify a concrete type after `:`",
            );
        }
        return;
    }
    push_typing_diag(
        ctx,
        line,
        col,
        format!("Variable `{var_name}` is missing a static type annotation"),
        "Add `: Type` or `:= expr` (except `:= null`)",
    );
}

pub(super) fn check_func_typing(ctx: &mut GdContext<'_>, start_idx: usize) -> usize {
    let func_line = ctx.lines[start_idx].line;
    let (params, ret_tail, next_idx) = collect_func_header(ctx.lines, start_idx);
    let func_allowed =
        has_godot_allow(&ctx.comments, func_line, "godot4-static-typing", ctx.config);

    if !func_allowed {
        for (param_line, param_text) in params {
            if !has_godot_allow(&ctx.comments, param_line, "godot4-static-typing", ctx.config)
                && !param_has_type(&param_text)
            {
                let name = param_text.split('=').next().unwrap_or(&param_text).trim();
                push_typing_diag(
                    ctx,
                    param_line,
                    1,
                    format!("Parameter `{name}` is missing a `: Type` annotation"),
                    "Annotate every function parameter with `: Type`",
                );
            }
        }
        if !has_return_type(&ret_tail) {
            push_typing_diag(
                ctx,
                func_line,
                1,
                "Function is missing an explicit `-> ReturnType` annotation".to_owned(),
                "Add `-> void` or the concrete return type before `:`",
            );
        }
    }

    next_idx
}

pub(super) struct FuncHeaderAcc {
    params: Vec<(u32, String)>,
    ret_tail: String,
    cur_param: String,
    cur_line: u32,
    state: HeaderParseState,
    depth: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HeaderParseState {
    BeforeOpenParen,
    InParams,
    AfterCloseParen,
}

impl FuncHeaderAcc {
    fn new(start_line: u32) -> Self {
        Self {
            params: Vec::new(),
            ret_tail: String::new(),
            cur_param: String::new(),
            cur_line: start_line,
            state: HeaderParseState::BeforeOpenParen,
            depth: 0,
        }
    }

    fn feed_line(&mut self, line_num: u32, code: &str) -> bool {
        for b in code.bytes() {
            match self.state {
                HeaderParseState::BeforeOpenParen if b == b'(' => {
                    self.state = HeaderParseState::InParams;
                    self.depth = 1;
                    self.cur_line = line_num;
                }
                HeaderParseState::InParams => self.feed_param_byte(line_num, b),
                HeaderParseState::AfterCloseParen if b == b':' => return true,
                HeaderParseState::AfterCloseParen => self.ret_tail.push(b as char),
                HeaderParseState::BeforeOpenParen => {}
            }
        }
        self.state == HeaderParseState::AfterCloseParen && !code.trim_end().ends_with('\\')
    }

    fn feed_param_byte(&mut self, line_num: u32, b: u8) {
        match b {
            b'(' | b'[' | b'{' => {
                self.depth += 1;
                self.cur_param.push(b as char);
            }
            b')' | b']' | b'}' => {
                // A stray closer (`func f(a]):`) must not underflow and drop the file's rules.
                self.depth = self.depth.saturating_sub(1);
                if self.depth == 0 && b == b')' {
                    push_param_if_nonempty(&mut self.params, self.cur_line, &mut self.cur_param);
                    self.state = HeaderParseState::AfterCloseParen;
                } else {
                    self.cur_param.push(b as char);
                }
            }
            b',' if self.depth == 1 => {
                push_param_if_nonempty(&mut self.params, self.cur_line, &mut self.cur_param);
                self.cur_line = line_num;
            }
            _ => {
                if self.cur_param.trim().is_empty() {
                    self.cur_line = line_num;
                }
                self.cur_param.push(b as char);
            }
        }
    }
}

pub(super) fn collect_func_header(
    lines: &[GdLine<'_>],
    start_idx: usize,
) -> (Vec<(u32, String)>, String, usize) {
    let mut acc = FuncHeaderAcc::new(lines[start_idx].line);
    let mut idx = start_idx;
    while idx < lines.len() {
        let line = &lines[idx];
        if !line.starts_in_str && acc.feed_line(line.line, &line.code) {
            return (acc.params, acc.ret_tail, idx + 1);
        }
        idx += 1;
    }
    (acc.params, acc.ret_tail, idx)
}

pub(super) fn push_param_if_nonempty(params: &mut Vec<(u32, String)>, line: u32, buf: &mut String) {
    let trimmed = buf.trim().to_owned();
    buf.clear();
    if !trimmed.is_empty() {
        params.push((line, trimmed));
    }
}

pub(super) fn param_has_type(param: &str) -> bool {
    let mut depth = 0usize;
    let mut before_eq = param;
    for (idx, b) in param.bytes().enumerate() {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b'=' if depth == 0 => {
                before_eq = &param[..idx];
                break;
            }
            _ => {}
        }
    }
    let Some((name, ty)) = before_eq.split_once(':') else {
        return false;
    };
    !name.trim().is_empty() && !ty.trim().is_empty()
}

pub(super) fn has_return_type(ret_tail: &str) -> bool {
    let Some((_, after)) = ret_tail.split_once("->") else {
        return false;
    };
    !after.trim().is_empty()
}

pub(super) fn push_typing_diag(
    ctx: &mut GdContext<'_>,
    line: u32,
    col: u32,
    message: String,
    suggestion: &str,
) {
    push_diag(
        &mut ctx.diagnostics,
        "godot4-static-typing",
        Severity::Error,
        ctx.file,
        (line, col),
        message,
        Some(suggestion),
    );
}
