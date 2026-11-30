---
type: Code Module
title: sonar
description: "2 source files, 25 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:25:03.862Z"
x-anvil-paths:
  - crates/anvil-core/src/sonar/**
  - crates/anvil-core/src/sonar.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: 785bcab5d344a952
---
# sonar

## Purpose

2 source files, 25 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `SonarProperties` - `crates/anvil-core/src/sonar.rs:23`
- `class` `GateCondition` - `crates/anvil-core/src/sonar.rs:32`
- `class` `QualityGateReport` - `crates/anvil-core/src/sonar.rs:42`
- `class` `SonarIssue` - `crates/anvil-core/src/sonar.rs:49`
- `function` `parse_sonar_properties` - `crates/anvil-core/src/sonar.rs:59`
- `function` `check_cognitive_complexity` - `crates/anvil-core/src/sonar.rs:87`
- `function` `fetch_quality_gate` - `crates/anvil-core/src/sonar.rs:123`
- `function` `fetch_new_code_issues` - `crates/anvil-core/src/sonar.rs:158`
- `function` `has_allow_comment` - `crates/anvil-core/src/sonar.rs:209`
- `function` `collect_fn_blocks` - `crates/anvil-core/src/sonar/complexity.rs:5`
- `function` `match_fn_header` - `crates/anvil-core/src/sonar/complexity.rs:32`
- `function` `find_brace_block_end` - `crates/anvil-core/src/sonar/complexity.rs:59`
- `function` `find_indent_block_end` - `crates/anvil-core/src/sonar/complexity.rs:80`
- `function` `score_block_complexity` - `crates/anvil-core/src/sonar/complexity.rs:97`
- `function` `score_brace_complexity` - `crates/anvil-core/src/sonar/complexity.rs:104`
- `function` `has_ternary_op` - `crates/anvil-core/src/sonar/complexity.rs:135`
- `function` `score_indent_complexity` - `crates/anvil-core/src/sonar/complexity.rs:158`
- `function` `strip_strings_and_comments` - `crates/anvil-core/src/sonar/complexity.rs:184`
- `function` `advance_quoted` - `crates/anvil-core/src/sonar/complexity.rs:236`
- `function` `skip_rust_char_literal` - `crates/anvil-core/src/sonar/complexity.rs:246`
- `function` `leading_indent_cols` - `crates/anvil-core/src/sonar/complexity.rs:263`
- `function` `count_word_ops` - `crates/anvil-core/src/sonar/complexity.rs:267`
- `function` `has_branch_keyword` - `crates/anvil-core/src/sonar/complexity.rs:283`
- `function` `count_logical_ops` - `crates/anvil-core/src/sonar/complexity.rs:303`
- `function` `count_char` - `crates/anvil-core/src/sonar/complexity.rs:307`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
