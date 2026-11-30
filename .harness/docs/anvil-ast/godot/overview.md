---
type: Code Module
title: godot
description: "7 source files, 53 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:29:28.527Z"
x-anvil-paths:
  - crates/anvil-ast/src/godot/**
  - crates/anvil-ast/src/godot.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: 996e9b70c127738d
---
# godot

## Purpose

7 source files, 53 exported symbols.

## Responsibilities

Analyzes Godot files without a tree-sitter grammar: GDScript (`.gd`) by scanning lines with
strings and comments masked, plus scenes and shaders. It extracts symbols and edges and reports
the Godot 4 rules (tab indentation, static typing, Godot 3 syntax, `CharacterBody` velocity)
and the shared ones: `no-todo-comments`, `no-debug-helpers` for a `breakpoint` statement, and
`no-escape-hatches` for `@warning_ignore(...)` / `@warning_ignore_start`. Without a grammar,
commented-out GDScript code is not detected.

## Public interface

<!-- anvil:outline:start -->
- `module` `gdscript` - `crates/anvil-ast/src/godot.rs:3`
- `module` `scene` - `crates/anvil-ast/src/godot.rs:4`
- `function` `analyze_godot` - `crates/anvil-ast/src/godot.rs:15`
- `function` `is_ident_char` - `crates/anvil-ast/src/godot.rs:51`
- `function` `has_godot_allow` - `crates/anvil-ast/src/godot.rs:55`
- `function` `push_diag` - `crates/anvil-ast/src/godot.rs:74`
- `function` `analyze` - `crates/anvil-ast/src/godot/gdscript.rs:52`
- `function` `extract_all` - `crates/anvil-ast/src/godot/gdscript/extract.rs:5`
- `function` `push_gd_func` - `crates/anvil-ast/src/godot/gdscript/extract.rs:48`
- `function` `extract_line_decls` - `crates/anvil-ast/src/godot/gdscript/extract.rs:66`
- `function` `push_gd_symbol` - `crates/anvil-ast/src/godot/gdscript/extract.rs:115`
- `function` `extract_extends_target` - `crates/anvil-ast/src/godot/gdscript/extract.rs:138`
- `function` `extract_after_kw` - `crates/anvil-ast/src/godot/gdscript/extract.rs:149`
- `function` `extract_func_name` - `crates/anvil-ast/src/godot/gdscript/extract.rs:157`
- `function` `extract_export_var_name` - `crates/anvil-ast/src/godot/gdscript/extract.rs:168`
- `function` `read_ident` - `crates/anvil-ast/src/godot/gdscript/extract.rs:181`
- `function` `strip_gd_prefixes` - `crates/anvil-ast/src/godot/gdscript/extract.rs:186`
- `function` `find_matching_paren` - `crates/anvil-ast/src/godot/gdscript/extract.rs:213`
- `function` `leading_indent_level` - `crates/anvil-ast/src/godot/gdscript/extract.rs:230`
- `function` `compute_block_end_line` - `crates/anvil-ast/src/godot/gdscript/extract.rs:243`
- `function` `paren_delta` - `crates/anvil-ast/src/godot/gdscript/extract.rs:276`
- `function` `extract_preloads` - `crates/anvil-ast/src/godot/gdscript/extract.rs:284`
- `function` `extract_connects` - `crates/anvil-ast/src/godot/gdscript/extract.rs:311`
- `function` `parse_connect_target` - `crates/anvil-ast/src/godot/gdscript/extract.rs:340`
- `function` `is_inside_outer_string` - `crates/anvil-ast/src/godot/gdscript/extract.rs:357`
- `function` `run_all_rules` - `crates/anvil-ast/src/godot/gdscript/rules.rs:5`
- `function` `starts_with_kw` - `crates/anvil-ast/src/godot/gdscript/rules.rs:28`
- `function` `has_named_func_paren` - `crates/anvil-ast/src/godot/gdscript/rules.rs:32`
- `function` `check_tabs_only` - `crates/anvil-ast/src/godot/gdscript/rules.rs:40`
- `function` `check_todo_comment` - `crates/anvil-ast/src/godot/gdscript/rules.rs:59`
- `function` `check_godot3_syntax` - `crates/anvil-ast/src/godot/gdscript/rules.rs:81`
- `function` `check_gd3_keywords` - `crates/anvil-ast/src/godot/gdscript/rules.rs:91`
- `function` `check_gd3_calls` - `crates/anvil-ast/src/godot/gdscript/rules.rs:117`
- `function` `check_gd3_identifiers` - `crates/anvil-ast/src/godot/gdscript/rules.rs:148`
- `function` `check_move_and_slide_args` - `crates/anvil-ast/src/godot/gdscript/rules.rs:174`
- `function` `push_gd3_diag` - `crates/anvil-ast/src/godot/gdscript/rules.rs:203`
- `function` `check_var_and_velocity` - `crates/anvil-ast/src/godot/gdscript/rules.rs:215`
- `function` `scan_gd_lines` - `crates/anvil-ast/src/godot/gdscript/scan.rs:5`
- `function` `scan_single_line` - `crates/anvil-ast/src/godot/gdscript/scan.rs:18`
- `function` `is_triple_quote` - `crates/anvil-ast/src/godot/gdscript/scan.rs:52`
- `function` `advance_triple_str` - `crates/anvil-ast/src/godot/gdscript/scan.rs:59`
- `function` `advance_single_str` - `crates/anvil-ast/src/godot/gdscript/scan.rs:83`
- `function` `detects_character_body` - `crates/anvil-ast/src/godot/gdscript/scan.rs:115`
- `function` `check_var_type_annotation` - `crates/anvil-ast/src/godot/gdscript/typing.rs:5`
- `function` `check_func_typing` - `crates/anvil-ast/src/godot/gdscript/typing.rs:51`
- `class` `FuncHeaderAcc` - `crates/anvil-ast/src/godot/gdscript/typing.rs:86`
- `class` `HeaderParseState` - `crates/anvil-ast/src/godot/gdscript/typing.rs:96`
- `function` `collect_func_header` - `crates/anvil-ast/src/godot/gdscript/typing.rs:161`
- `function` `push_param_if_nonempty` - `crates/anvil-ast/src/godot/gdscript/typing.rs:177`
- `function` `param_has_type` - `crates/anvil-ast/src/godot/gdscript/typing.rs:185`
- `function` `has_return_type` - `crates/anvil-ast/src/godot/gdscript/typing.rs:205`
- `function` `push_typing_diag` - `crates/anvil-ast/src/godot/gdscript/typing.rs:212`
- `function` `analyze` - `crates/anvil-ast/src/godot/scene.rs:39`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
