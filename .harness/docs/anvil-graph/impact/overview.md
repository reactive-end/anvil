---
type: Code Module
title: impact
description: "15 source files, 42 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:25:04.110Z"
x-anvil-paths:
  - crates/anvil-graph/src/impact/**
  - crates/anvil-graph/src/impact.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: f10392002c28e5c9
---
# impact

## Purpose

15 source files, 42 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `ImpactedItem` - `crates/anvil-graph/src/impact.rs:32`
- `class` `BlastRadiusReport` - `crates/anvil-graph/src/impact.rs:41`
- `function` `compute_blast_radius` - `crates/anvil-graph/src/impact.rs:50`
- `function` `check_boundaries` - `crates/anvil-graph/src/impact/boundaries.rs:18`
- `function` `collect_violations` - `crates/anvil-graph/src/impact/boundaries/arch.rs:42`
- `constant` `RULE` - `crates/anvil-graph/src/impact/guard.rs:24`
- `class` `OverengineeringFinding` - `crates/anvil-graph/src/impact/guard.rs:29`
- `class` `OverengineeringReport` - `crates/anvil-graph/src/impact/guard.rs:41`
- `function` `check_overengineering` - `crates/anvil-graph/src/impact/guard.rs:48`
- `function` `is_checked_language` - `crates/anvil-graph/src/impact/guard/conventions.rs:77`
- `function` `base_stem` - `crates/anvil-graph/src/impact/guard/conventions.rs:108`
- `function` `is_test_like` - `crates/anvil-graph/src/impact/guard/conventions.rs:114`
- `function` `is_ignored_path` - `crates/anvil-graph/src/impact/guard/conventions.rs:125`
- `function` `is_entry_point` - `crates/anvil-graph/src/impact/guard/conventions.rs:138`
- `function` `is_framework_managed` - `crates/anvil-graph/src/impact/guard/conventions.rs:214`
- `function` `is_macro_reached` - `crates/anvil-graph/src/impact/guard/conventions.rs:233`
- `class` `Corpus` - `crates/anvil-graph/src/impact/guard/text.rs:18`
- `method` `mentioned_outside` - `crates/anvil-graph/src/impact/guard/text.rs:24`
- `function` `count_word` - `crates/anvil-graph/src/impact/guard/text.rs:62`
- `function` `allows_file` - `crates/anvil-graph/src/impact/guard/text.rs:85`
- `function` `allows_symbol` - `crates/anvil-graph/src/impact/guard/text.rs:94`
- `function` `collect_sibling_tests` - `crates/anvil-graph/src/impact/sibling.rs:6`
- `function` `is_test_file` - `crates/anvil-graph/src/impact/sibling.rs:89`
- `function` `is_screen_file` - `crates/anvil-graph/src/impact/sibling.rs:111`
- `function` `run_kotlin_tests` - `crates/anvil-graph/src/impact/tests_native.rs:22`
- `function` `run_rust_tests` - `crates/anvil-graph/src/impact/tests_native.rs:67`
- `function` `run_php_tests` - `crates/anvil-graph/src/impact/tests_native.rs:131`
- `function` `run_impacted_tests` - `crates/anvil-graph/src/impact/tests_runner.rs:19`
- `function` `exec_compressed` - `crates/anvil-graph/src/impact/tests_runner.rs:264`
- `function` `skip_output` - `crates/anvil-graph/src/impact/tests_runner.rs:303`
- `function` `run_impacted_typecheck` - `crates/anvil-graph/src/impact/typecheck.rs:27`
- `function` `resolve_gradle_bin` - `crates/anvil-graph/src/impact/typecheck.rs:157`
- `function` `filter_typecheck_output` - `crates/anvil-graph/src/impact/typecheck_filter.rs:16`
- `function` `line_matches_path` - `crates/anvil-graph/src/impact/typecheck_filter.rs:143`
- `function` `run_godot_check` - `crates/anvil-graph/src/impact/typecheck_godot.rs:20`
- `function` `resolve_godot_project_for_script` - `crates/anvil-graph/src/impact/typecheck_godot.rs:133`
- `function` `run_php_typecheck` - `crates/anvil-graph/src/impact/typecheck_php.rs:16`
- `function` `build_php_tool_command` - `crates/anvil-graph/src/impact/typecheck_php.rs:51`
- `function` `prepend_php_dir_to_path` - `crates/anvil-graph/src/impact/typecheck_php.rs:70`
- `function` `build_vue_or_ts_typecheck_command` - `crates/anvil-graph/src/impact/typecheck_ts.rs:19`
- `function` `build_ts_typecheck_command` - `crates/anvil-graph/src/impact/typecheck_ts.rs:34`
- `function` `run_ts_typecheck` - `crates/anvil-graph/src/impact/typecheck_ts.rs:60`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
