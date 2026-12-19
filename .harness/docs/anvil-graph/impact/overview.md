---
type: Code Module
title: impact
description: "Tier 1 of `anvil check`: reverse-BFS blast radius, targeted tests, filtered typechecks, architecture boundaries, and the unused-new-code guard."
status: draft
generated:
  by: anvil/0.14.5
  at: "2026-12-19T15:09:25.313Z"
sources:
  - id: impact
    resource: "../../../../crates/anvil-graph/src/impact/"
    title: crates/anvil-graph/src/impact/**
    last_modified: "2026-12-01T11:59:33-04:00"
  - id: impact.rs
    resource: "../../../../crates/anvil-graph/src/impact.rs"
    title: crates/anvil-graph/src/impact.rs
    last_modified: "2026-11-30T12:23:19-04:00"
x-anvil-paths:
  - crates/anvil-graph/src/impact/**
  - crates/anvil-graph/src/impact.rs
x-anvil-synced-commit: a805ae4f0817
x-anvil-synced-digest: 98a5ab39da8c2384
---

# Purpose

Running every test and a full typecheck after each edit is slow; following the graph backwards from the changed files finds what can break and runs only that.

# Responsibilities

- `impact.rs`: reverse BFS from the changed files and the mapping to test suites.
- `tests_runner`, `tests_native`, `sibling`: targeted test runs (including Rust and Kotlin/Gradle) and sibling test discovery.
- `typecheck*`: native compilers and typecheckers per stack (TypeScript, PHP, Godot, ...), output filtered to the changed files and compressed.
- `boundaries`, `arch`, `conventions`: architecture layer rules and import cycles.
- `guard`: new code that no non-test file uses.

# Public interface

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
