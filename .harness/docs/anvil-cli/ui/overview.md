---
type: Code Module
title: ui
description: "Terminal presentation for the CLI: colours with TTY and `NO_COLOR` detection, cards, the Braille anvil banner, and the interactive prompts of `anvil init`."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:16.723Z"
sources:
  - id: ui
    resource: "../../../../crates/anvil-cli/src/ui/"
    title: crates/anvil-cli/src/ui/**
    last_modified: "2026-11-28T22:05:27-04:00"
  - id: ui.rs
    resource: "../../../../crates/anvil-cli/src/ui.rs"
    title: crates/anvil-cli/src/ui.rs
    last_modified: "2026-11-28T11:02:34-04:00"
x-anvil-paths:
  - crates/anvil-cli/src/ui/**
  - crates/anvil-cli/src/ui.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Gives every command one consistent look and keeps interactive input (selects, multi-selects, file pickers) out of the command logic.

# Responsibilities

- `ui.rs`: styling, TTY and `NO_COLOR` detection, structured cards, and the banner art (`ANVIL_ART_LINES`).
- `prompt`: Clack-style arrow-key prompts, with `state` (key handling) and `render` (frames truncated to the terminal width).
- `file_picker`: native OS file dialog with a TUI browser fallback for picking JSON files.

# Public interface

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

# Invariants

- Without a TTY, or with `NO_COLOR`, output carries no colour codes.

# Dependencies

The terminal only; the banner art is also the source of `docs/anvil-logo.svg` ([scripts](../../anvil/scripts/overview.md)).

# Related

- [cli](../cli/overview.md)
- [scripts](../../anvil/scripts/overview.md)
