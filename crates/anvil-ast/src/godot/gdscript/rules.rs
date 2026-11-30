//! Tier 0 Godot 4 rules over scanned lines: indentation, deferred comments, Godot 3 syntax.

use super::*;

pub(super) fn run_all_rules(ctx: &mut GdContext<'_>) {
    let mut idx = 0usize;
    while idx < ctx.lines.len() {
        let line = &ctx.lines[idx];
        check_todo_comment(ctx, line);

        if line.starts_in_str {
            idx += 1;
            continue;
        }
        check_tabs_only(ctx, line);
        check_breakpoint(ctx, line);
        check_warning_ignore(ctx, line);
        check_godot3_syntax(ctx, line);
        check_var_and_velocity(ctx, line);

        let stmt = strip_gd_prefixes(line.code.trim_start());
        if starts_with_kw(stmt, "func") && has_named_func_paren(stmt) {
            idx = check_func_typing(ctx, idx);
            continue;
        }
        idx += 1;
    }
}

pub(super) fn starts_with_kw(s: &str, kw: &str) -> bool {
    s.strip_prefix(kw).is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

pub(super) fn has_named_func_paren(stmt: &str) -> bool {
    let after = stmt[4..].trim_start();
    let Some(name) = read_ident(after) else {
        return false;
    };
    after[name.len()..].trim_start().starts_with('(')
}

pub(super) fn check_tabs_only(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    let trimmed = line.raw.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || !line.raw.starts_with(' ') {
        return;
    }
    if has_godot_allow(&ctx.comments, line.line, "godot4-tabs-only", ctx.config) {
        return;
    }
    push_diag(
        &mut ctx.diagnostics,
        "godot4-tabs-only",
        Severity::Warning,
        ctx.file,
        (line.line, 1),
        "GDScript indentation should use tabs instead of leading spaces".to_owned(),
        Some("Replace leading spaces with tab characters"),
    );
}

/// `breakpoint` halts the game in the editor's debugger: a leftover once debugging is done.
pub(super) fn check_breakpoint(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    let stmt = line.code.trim().trim_end_matches(';').trim_end();
    if stmt != "breakpoint" {
        return;
    }
    if has_godot_allow(&ctx.comments, line.line, crate::rules::debug_helpers::RULE, ctx.config) {
        return;
    }
    let col = (line.code.len() - line.code.trim_start().len() + 1) as u32;
    push_diag(
        &mut ctx.diagnostics,
        crate::rules::debug_helpers::RULE,
        Severity::Error,
        ctx.file,
        (line.line, col),
        "Debugging leftover `breakpoint` added".to_owned(),
        Some(
            "Remove it; if the stop is the contract, add `# anvil-allow(no-debug-helpers): <reason> [<ref>]`",
        ),
    );
}

/// `@warning_ignore(...)` (and `@warning_ignore_start`) silences the GDScript analyzer.
pub(super) fn check_warning_ignore(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    let Some(at) = line.code.find("@warning_ignore") else {
        return;
    };
    let tail = &line.code[at + "@warning_ignore".len()..];
    if !(tail.starts_with('(') || tail.starts_with("_start")) {
        return;
    }
    if has_godot_allow(&ctx.comments, line.line, "no-warning-ignore", ctx.config) {
        return;
    }
    push_diag(
        &mut ctx.diagnostics,
        "no-escape-hatches",
        Severity::Error,
        ctx.file,
        (line.line, at as u32 + 1),
        "Disallowed escape hatch `@warning_ignore` without structured anvil-allow".to_owned(),
        Some("Fix the underlying issue or document with `anvil-allow(<rule>): <reason> [<ref>]`"),
    );
}

pub(super) fn check_todo_comment(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    let Some(comment) = line.comment else { return };
    let Some(re) = TODO_RE.get_or_init(|| Regex::new(r"\b(TODO|FIXME|HACK|XXX)\b").ok()).as_ref()
    else {
        return;
    };
    let Some(mat) = re.find(comment) else { return };
    if has_godot_allow(&ctx.comments, line.line, "no-todo-comments", ctx.config) {
        return;
    }
    let col = (line.raw.len() - comment.len() + mat.start() + 1) as u32;
    push_diag(
        &mut ctx.diagnostics,
        "no-todo-comments",
        Severity::Error,
        ctx.file,
        (line.line, col),
        format!("Disallowed `{}` marker in comment", mat.as_str()),
        Some("Resolve the work item or suppress with `# anvil-allow(no-todo-comments): <reason>`"),
    );
}

pub(super) fn check_godot3_syntax(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    if has_godot_allow(&ctx.comments, line.line, "godot4-no-godot3-syntax", ctx.config) {
        return;
    }
    check_gd3_keywords(ctx, line);
    check_gd3_calls(ctx, line);
    check_gd3_identifiers(ctx, line);
    check_move_and_slide_args(ctx, line);
}

pub(super) fn check_gd3_keywords(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    if line.code.trim() == "tool" {
        let col = line.code.find("tool").map_or(1, |i| i as u32 + 1);
        push_gd3_diag(ctx, line.line, col, "tool", "Use `@tool` in Godot 4");
    }
    let Some(re) = GD3_KW_RE
        .get_or_init(|| Regex::new(r"\bonready\s+var\b|\bexport\s+var\b|\bexport\s*\(").ok())
        .as_ref()
    else {
        return;
    };
    for mat in re.find_iter(&line.code) {
        let prev = mat.start().checked_sub(1).and_then(|i| line.code.as_bytes().get(i).copied());
        if matches!(prev, Some(b'@' | b'.')) {
            continue;
        }
        let text = mat.as_str();
        let hint = if text.starts_with("onready") {
            "Use `@onready var` in Godot 4"
        } else {
            "Use `@export` annotations in Godot 4"
        };
        push_gd3_diag(ctx, line.line, mat.start() as u32 + 1, text, hint);
    }
}

pub(super) fn check_gd3_calls(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    let Some(re) = GD3_CALL_RE
        .get_or_init(|| {
            Regex::new(
                r"(\.instance\s*\(|\byield\s*\(|\bdeg2rad\s*\(|\brad2deg\s*\(|\brand_range\s*\()",
            )
            .ok()
        })
        .as_ref()
    else {
        return;
    };
    for mat in re.find_iter(&line.code) {
        let text = mat.as_str();
        if text.starts_with("yield")
            && mat.start() > 0
            && line.code.as_bytes().get(mat.start() - 1) == Some(&b'.')
        {
            continue;
        }
        let hint = match text.trim_start_matches('.').split('(').next().unwrap_or("") {
            "instance" => "Use `.instantiate()` in Godot 4",
            "yield" => "Use `await` in Godot 4",
            "deg2rad" => "Use `deg_to_rad()` in Godot 4",
            "rad2deg" => "Use `rad_to_deg()` in Godot 4",
            _ => "Use `randf_range()` or `randi_range()` in Godot 4",
        };
        push_gd3_diag(ctx, line.line, mat.start() as u32 + 1, text.trim_end(), hint);
    }
}

pub(super) fn check_gd3_identifiers(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    let Some(re) = GD3_IDENT_RE
        .get_or_init(|| {
            Regex::new(r"\b(?:Spatial|KinematicBody2D|KinematicBody|MeshInstance|SpatialMaterial|AnimatedSprite|Position2D|Position3D|OS\.window_size)\b").ok()
        })
        .as_ref()
    else {
        return;
    };
    for mat in re.find_iter(&line.code) {
        let matched = mat.as_str();
        let hint = match matched {
            "Spatial" => "Use `Node3D` in Godot 4",
            "KinematicBody2D" => "Use `CharacterBody2D` in Godot 4",
            "KinematicBody" => "Use `CharacterBody3D` in Godot 4",
            "MeshInstance" => "Use `MeshInstance3D` in Godot 4",
            "SpatialMaterial" => "Use `StandardMaterial3D` in Godot 4",
            "AnimatedSprite" => "Use `AnimatedSprite2D` in Godot 4",
            "Position2D" => "Use `Marker2D` in Godot 4",
            "Position3D" => "Use `Marker3D` in Godot 4",
            _ => "Use `DisplayServer.window_get_size()` or `get_window().size` in Godot 4",
        };
        push_gd3_diag(ctx, line.line, mat.start() as u32 + 1, matched, hint);
    }
}

pub(super) fn check_move_and_slide_args(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    let mut search_from = 0usize;
    while let Some(rel) = line.code[search_from..].find("move_and_slide") {
        let pos = search_from + rel;
        search_from = pos + "move_and_slide".len();
        let prev_ok = pos == 0 || !is_ident_char(line.code.as_bytes()[pos - 1]);
        if !prev_ok {
            continue;
        }
        let after = line.code[search_from..].trim_start();
        if !after.starts_with('(') {
            continue;
        }
        let has_args = match find_matching_paren(after) {
            Some(close_idx) => !after[1..close_idx].trim().is_empty(),
            None => !after[1..].trim().is_empty(),
        };
        if has_args {
            push_gd3_diag(
                ctx,
                line.line,
                pos as u32 + 1,
                "move_and_slide(...)",
                "Godot 4 `move_and_slide()` takes zero arguments; assign `velocity` before calling",
            );
        }
    }
}

pub(super) fn push_gd3_diag(ctx: &mut GdContext<'_>, line: u32, col: u32, token: &str, hint: &str) {
    push_diag(
        &mut ctx.diagnostics,
        "godot4-no-godot3-syntax",
        Severity::Error,
        ctx.file,
        (line, col),
        format!("Godot 3 syntax `{token}` is not valid in Godot 4"),
        Some(hint),
    );
}

pub(super) fn check_var_and_velocity(ctx: &mut GdContext<'_>, line: &GdLine<'_>) {
    let stmt = strip_gd_prefixes(line.code.trim_start());
    if !starts_with_kw(stmt, "var") {
        return;
    }
    let after_var = stmt[3..].trim_start();
    let Some(var_name) = read_ident(after_var) else {
        return;
    };
    let col = (line.code.len() - stmt.len() + 1) as u32;

    if ctx.extends_character_body
        && var_name == "velocity"
        && !has_godot_allow(&ctx.comments, line.line, "godot4-characterbody-velocity", ctx.config)
    {
        push_diag(
            &mut ctx.diagnostics,
            "godot4-characterbody-velocity",
            Severity::Error,
            ctx.file,
            (line.line, col),
            "Do not redeclare `var velocity` in a CharacterBody2D/CharacterBody3D script"
                .to_owned(),
            Some("Use the built-in `velocity` property directly"),
        );
    }

    if has_godot_allow(&ctx.comments, line.line, "godot4-static-typing", ctx.config) {
        return;
    }
    check_var_type_annotation(ctx, line.line, col, &var_name, &after_var[var_name.len()..]);
}
