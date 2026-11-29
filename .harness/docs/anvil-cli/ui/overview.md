---
type: Code Module
title: ui
description: "5 source files, 69 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:06.649Z"
x-anvil-paths:
  - crates/anvil-cli/src/ui/**
  - crates/anvil-cli/src/ui.rs
x-anvil-synced-commit: db88ea78dc1b
---
# ui

## Purpose

5 source files, 69 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `file_picker` - `crates/anvil-cli/src/ui.rs:3`
- `module` `prompt` - `crates/anvil-cli/src/ui.rs:4`
- `constant` `PLAIN_ANVIL_BANNER` - `crates/anvil-cli/src/ui.rs:41`
- `function` `init_color_mode` - `crates/anvil-cli/src/ui.rs:65`
- `function` `colors_enabled` - `crates/anvil-cli/src/ui.rs:95`
- `function` `stderr_colors_enabled` - `crates/anvil-cli/src/ui.rs:104`
- `function` `render_banner` - `crates/anvil-cli/src/ui.rs:113`
- `function` `print_banner_if_tty` - `crates/anvil-cli/src/ui.rs:149`
- `function` `print_section` - `crates/anvil-cli/src/ui.rs:156`
- `function` `print_kv` - `crates/anvil-cli/src/ui.rs:165`
- `function` `print_status_row` - `crates/anvil-cli/src/ui.rs:174`
- `function` `bold` - `crates/anvil-cli/src/ui.rs:183`
- `function` `dim` - `crates/anvil-cli/src/ui.rs:187`
- `function` `accent` - `crates/anvil-cli/src/ui.rs:191`
- `function` `cyan` - `crates/anvil-cli/src/ui.rs:195`
- `function` `green` - `crates/anvil-cli/src/ui.rs:199`
- `function` `yellow` - `crates/anvil-cli/src/ui.rs:203`
- `function` `red` - `crates/anvil-cli/src/ui.rs:207`
- `function` `ok_badge` - `crates/anvil-cli/src/ui.rs:211`
- `function` `warn_badge` - `crates/anvil-cli/src/ui.rs:215`
- `function` `fail_badge` - `crates/anvil-cli/src/ui.rs:219`
- `function` `error_badge` - `crates/anvil-cli/src/ui.rs:223`
- `function` `info_badge` - `crates/anvil-cli/src/ui.rs:227`
- `function` `bar` - `crates/anvil-cli/src/ui.rs:232`
- `function` `stderr_error` - `crates/anvil-cli/src/ui.rs:243`
- `class` `BrowserEntry` - `crates/anvil-cli/src/ui/file_picker.rs:12`
- `function` `pick_json_file` - `crates/anvil-cli/src/ui/file_picker.rs:22`
- `function` `browse_file_tui` - `crates/anvil-cli/src/ui/file_picker.rs:122`
- `function` `list_browser_entries` - `crates/anvil-cli/src/ui/file_picker.rs:157`
- `class` `SelectOption` - `crates/anvil-cli/src/ui/prompt.rs:30`
- `method` `new` - `crates/anvil-cli/src/ui/prompt.rs:37`
- `class` `PromptOutcome` - `crates/anvil-cli/src/ui/prompt.rs:44`
- `function` `is_interactive_tui` - `crates/anvil-cli/src/ui/prompt.rs:83`
- `function` `select` - `crates/anvil-cli/src/ui/prompt.rs:90`
- `function` `select_transient` - `crates/anvil-cli/src/ui/prompt.rs:101`
- `function` `emit_collapsed` - `crates/anvil-cli/src/ui/prompt.rs:111`
- `function` `multi_select` - `crates/anvil-cli/src/ui/prompt.rs:144`
- `function` `text_input` - `crates/anvil-cli/src/ui/prompt.rs:171`
- `function` `draw_frame` - `crates/anvil-cli/src/ui/prompt/render.rs:5`
- `function` `clear_frame` - `crates/anvil-cli/src/ui/prompt/render.rs:14`
- `function` `render_select_frame` - `crates/anvil-cli/src/ui/prompt/render.rs:24`
- `function` `visible_window` - `crates/anvil-cli/src/ui/prompt/render.rs:53`
- `function` `render_multi_frame` - `crates/anvil-cli/src/ui/prompt/render.rs:61`
- `function` `render_text_frame` - `crates/anvil-cli/src/ui/prompt/render.rs:86`
- `function` `render_header` - `crates/anvil-cli/src/ui/prompt/render.rs:103`
- `function` `format_option_row` - `crates/anvil-cli/src/ui/prompt/render.rs:115`
- `function` `format_footer` - `crates/anvil-cli/src/ui/prompt/render.rs:137`
- `function` `print_collapsed` - `crates/anvil-cli/src/ui/prompt/render.rs:142`
- `function` `print_cancelled` - `crates/anvil-cli/src/ui/prompt/render.rs:151`
- `function` `format_multi_summary` - `crates/anvil-cli/src/ui/prompt/render.rs:158`
- `function` `max_label_width` - `crates/anvil-cli/src/ui/prompt/render.rs:167`
- `function` `term_cols` - `crates/anvil-cli/src/ui/prompt/render.rs:172`
- `function` `truncate_plain` - `crates/anvil-cli/src/ui/prompt/render.rs:176`
- `class` `SelectState` - `crates/anvil-cli/src/ui/prompt/state.rs:6`
- `method` `new` - `crates/anvil-cli/src/ui/prompt/state.rs:12`
- `method` `move_up` - `crates/anvil-cli/src/ui/prompt/state.rs:17`
- `method` `move_down` - `crates/anvil-cli/src/ui/prompt/state.rs:23`
- `method` `apply_key` - `crates/anvil-cli/src/ui/prompt/state.rs:29`
- `class` `MultiSelectState` - `crates/anvil-cli/src/ui/prompt/state.rs:44`
- `method` `new` - `crates/anvil-cli/src/ui/prompt/state.rs:50`
- ... and 9 more exported symbols
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
