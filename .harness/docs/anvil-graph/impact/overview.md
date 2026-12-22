---
type: Code Module
title: impact
description: "Tier 1 of `anvil check`: reverse-BFS blast radius, targeted tests, filtered typechecks, architecture boundaries, and the unused-new-code guard."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:12.509Z"
sources:
  - id: impact
    resource: "../../../../crates/anvil-graph/src/impact/"
    title: crates/anvil-graph/src/impact/**
    last_modified: "2026-12-21T19:22:56-04:00"
  - id: impact.rs
    resource: "../../../../crates/anvil-graph/src/impact.rs"
    title: crates/anvil-graph/src/impact.rs
    last_modified: "2026-12-21T19:22:56-04:00"
x-anvil-paths:
  - crates/anvil-graph/src/impact/**
  - crates/anvil-graph/src/impact.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 1590426073f8891e
---

# Purpose

Running every test and a full typecheck after each edit is slow; following the graph backwards from the changed files finds what can break and runs only that.

# Responsibilities

- `impact.rs`: reverse BFS from the changed files and the mapping to test suites.
- `tests_runner`, `tests_native`, `sibling`: targeted test runs (including Rust and Kotlin/Gradle) and sibling test discovery. A changed test file is a related test itself, and so is a changed or impacted Rust source with `#[test]` functions inside (`add_inline_tests`): `cargo test -p` runs for its crate.
- `run_test_groups` gives each result with the test files it is about; `run_impacted_tests` is the flat
  list. In a checkout of an earlier commit the tools come from the repository it was made from.
- `tests_js`: Vitest, Jest, and `node --test`. Jest runs through the `test` script of `package.json` when that script gives it Node flags, environment, or its own config.
- `declared`: whether the project says it uses a tool this machine lacks. A declared one makes the result a `SkipReason::ToolMissing`, which `anvil check` reports as NOT VERIFIED; an unused one is `NotConfigured`.
- `typecheck*`: native compilers and typecheckers per stack (TypeScript, PHP, Godot, ...), output filtered to the changed files and compressed.
- `boundaries`, `arch`, `conventions`: architecture layer rules and import cycles.
- `guard`: new code that no non-test file uses.

# Public interface

<!-- anvil:outline:start -->
- `class` `ImpactedItem` - `crates/anvil-graph/src/impact.rs:36`
- `class` `BlastRadiusReport` - `crates/anvil-graph/src/impact.rs:45`
- `function` `compute_blast_radius` - `crates/anvil-graph/src/impact.rs:54`
- `function` `check_boundaries` - `crates/anvil-graph/src/impact/boundaries.rs:18`
- `function` `collect_violations` - `crates/anvil-graph/src/impact/boundaries/arch.rs:42`
- `function` `missing` - `crates/anvil-graph/src/impact/declared.rs:21`
- `function` `in_package_json` - `crates/anvil-graph/src/impact/declared.rs:35`
- `function` `in_composer_json` - `crates/anvil-graph/src/impact/declared.rs:43`
- `function` `in_python_project` - `crates/anvil-graph/src/impact/declared.rs:48`
- `constant` `RULE` - `crates/anvil-graph/src/impact/guard.rs:24`
- `class` `OverengineeringFinding` - `crates/anvil-graph/src/impact/guard.rs:29`
- `class` `OverengineeringReport` - `crates/anvil-graph/src/impact/guard.rs:41`
- `function` `check_overengineering` - `crates/anvil-graph/src/impact/guard.rs:48`
- `function` `is_checked_language` - `crates/anvil-graph/src/impact/guard/conventions.rs:69`
- `function` `base_stem` - `crates/anvil-graph/src/impact/guard/conventions.rs:100`
- `function` `is_test_like` - `crates/anvil-graph/src/impact/guard/conventions.rs:106`
- `function` `is_ignored_path` - `crates/anvil-graph/src/impact/guard/conventions.rs:118`
- `function` `is_output_path` - `crates/anvil-graph/src/impact/guard/conventions.rs:124`
- `function` `is_entry_point` - `crates/anvil-graph/src/impact/guard/conventions.rs:137`
- `function` `is_framework_managed` - `crates/anvil-graph/src/impact/guard/conventions.rs:213`
- `function` `is_macro_reached` - `crates/anvil-graph/src/impact/guard/conventions.rs:232`
- `class` `Corpus` - `crates/anvil-graph/src/impact/guard/text.rs:18`
- `method` `mentioned_outside` - `crates/anvil-graph/src/impact/guard/text.rs:24`
- `function` `count_word` - `crates/anvil-graph/src/impact/guard/text.rs:61`
- `function` `allows_file` - `crates/anvil-graph/src/impact/guard/text.rs:84`
- `function` `allows_symbol` - `crates/anvil-graph/src/impact/guard/text.rs:93`
- `function` `add_inline_tests` - `crates/anvil-graph/src/impact/sibling.rs:13`
- `function` `collect_sibling_tests` - `crates/anvil-graph/src/impact/sibling.rs:28`
- `function` `is_screen_file` - `crates/anvil-graph/src/impact/sibling.rs:114`
- `function` `run_js_tests` - `crates/anvil-graph/src/impact/tests_js.rs:21`
- `function` `run_kotlin_tests` - `crates/anvil-graph/src/impact/tests_native.rs:23`
- `function` `run_rust_tests` - `crates/anvil-graph/src/impact/tests_native.rs:68`
- `function` `run_php_tests` - `crates/anvil-graph/src/impact/tests_native.rs:132`
- `function` `run_impacted_tests` - `crates/anvil-graph/src/impact/tests_runner.rs:23`
- `class` `TestRun` - `crates/anvil-graph/src/impact/tests_runner.rs:34`
- `method` `failed` - `crates/anvil-graph/src/impact/tests_runner.rs:40`
- `method` `passed` - `crates/anvil-graph/src/impact/tests_runner.rs:45`
- `function` `run_test_groups` - `crates/anvil-graph/src/impact/tests_runner.rs:51`
- `function` `resolve_bin_subrepo_or_root` - `crates/anvil-graph/src/impact/tests_runner.rs:163`
- `function` `group_by_subrepo` - `crates/anvil-graph/src/impact/tests_runner.rs:177`
- `function` `exec_compressed` - `crates/anvil-graph/src/impact/tests_runner.rs:204`
- `function` `run_impacted_typecheck` - `crates/anvil-graph/src/impact/typecheck.rs:28`
- `function` `resolve_gradle_bin` - `crates/anvil-graph/src/impact/typecheck.rs:158`
- `function` `filter_typecheck_output` - `crates/anvil-graph/src/impact/typecheck_filter.rs:16`
- `function` `line_matches_path` - `crates/anvil-graph/src/impact/typecheck_filter.rs:135`
- `function` `run_godot_check` - `crates/anvil-graph/src/impact/typecheck_godot.rs:20`
- `function` `resolve_godot_project_for_script` - `crates/anvil-graph/src/impact/typecheck_godot.rs:125`
- `function` `run_php_typecheck` - `crates/anvil-graph/src/impact/typecheck_php.rs:16`
- `function` `build_php_tool_command` - `crates/anvil-graph/src/impact/typecheck_php.rs:46`
- `function` `prepend_php_dir_to_path` - `crates/anvil-graph/src/impact/typecheck_php.rs:65`
- `function` `build_vue_or_ts_typecheck_command` - `crates/anvil-graph/src/impact/typecheck_ts.rs:20`
- `function` `build_ts_typecheck_command` - `crates/anvil-graph/src/impact/typecheck_ts.rs:35`
- `function` `run_ts_typecheck` - `crates/anvil-graph/src/impact/typecheck_ts.rs:61`
<!-- anvil:outline:end -->

# Invariants

- A class that implements an interface reaches, at its own depth, the interface and the members
  it declares: a change to an implementation impacts whoever injects the interface or calls its
  members. The reverse BFS does not climb from there to the interface's file or to the other
  classes implementing it, which did not change. An interface that changed (or depends on what
  changed) still impacts every implementation.
- The guard treats a graph edge as proof of use and confirms a missing edge with a word search before reporting; what the graph cannot see (entry points, frameworks, macros) is left alone. New code under `docs`, `scripts`, `migrations`, or `.storybook` is not checked, but a call from there still counts as a use; only dependencies, build output, and generated code are left out of the word search.

# Dependencies

[model](../model/overview.md), [resolvers](../resolvers/overview.md), and the compressor of `anvil-core`.

# Related

- [builder](../builder/overview.md)
- [query](../query/overview.md)
- [compressor](../../anvil-core/compressor/overview.md)
