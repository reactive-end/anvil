---
type: Code Module
title: sonar
description: "Opt-in SonarQube integration: reads `sonar-project.properties`, scores cognitive complexity locally as a Tier 0 check, and queries quality gates and issues through the Web API."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:20.435Z"
sources:
  - id: sonar
    resource: "../../../../crates/anvil-core/src/sonar/"
    title: crates/anvil-core/src/sonar/**
    last_modified: "2026-11-28T22:05:28-04:00"
  - id: sonar.rs
    resource: "../../../../crates/anvil-core/src/sonar.rs"
    title: crates/anvil-core/src/sonar.rs
    last_modified: "2026-11-30T02:19:03-04:00"
x-anvil-paths:
  - crates/anvil-core/src/sonar/**
  - crates/anvil-core/src/sonar.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Teams that gate merges on SonarQube want to know before pushing; a local complexity score and the server's own answers bring that feedback into `anvil check`.

# Responsibilities

- Project properties parsing and the Web API client (`qualitygates`, `issues`).
- `complexity`: local cognitive-complexity scoring of function blocks, branches, and logical operators.

# Public interface

<!-- anvil:outline:start -->
- `class` `SonarProperties` - `crates/anvil-core/src/sonar.rs:23`
- `class` `GateCondition` - `crates/anvil-core/src/sonar.rs:32`
- `class` `QualityGateReport` - `crates/anvil-core/src/sonar.rs:42`
- `class` `SonarIssue` - `crates/anvil-core/src/sonar.rs:49`
- `function` `parse_sonar_properties` - `crates/anvil-core/src/sonar.rs:59`
- `function` `check_cognitive_complexity` - `crates/anvil-core/src/sonar.rs:87`
- `function` `fetch_quality_gate` - `crates/anvil-core/src/sonar.rs:124`
- `function` `fetch_new_code_issues` - `crates/anvil-core/src/sonar.rs:159`
- `function` `has_allow_comment` - `crates/anvil-core/src/sonar.rs:210`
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

# Invariants

- Nothing runs unless the project opted in.
- A function can be waived with an `anvil-allow` marker.

# Dependencies

`allow_marker` and the shared traits of `anvil-core`; a reachable SonarQube server for the Web API part.

# Related

- [compressor](../compressor/overview.md)
