---
type: Code Module
title: duplication
description: "2 source files, 12 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:24:55.176Z"
x-anvil-paths:
  - crates/anvil-core/src/duplication/**
  - crates/anvil-core/src/duplication.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: bd42cf784709789b
---
# duplication

## Purpose

2 source files, 12 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `constant` `RULE` - `crates/anvil-core/src/duplication.rs:20`
- `function` `check_added_duplication` - `crates/anvil-core/src/duplication.rs:43`
- `typealias` `NormLine` - `crates/anvil-core/src/duplication/lines.rs:57`
- `function` `collapse` - `crates/anvil-core/src/duplication/lines.rs:69`
- `function` `normalize` - `crates/anvil-core/src/duplication/lines.rs:74`
- `function` `hashed_lines` - `crates/anvil-core/src/duplication/lines.rs:103`
- `function` `window_hash` - `crates/anvil-core/src/duplication/lines.rs:113`
- `function` `is_checked_path` - `crates/anvil-core/src/duplication/lines.rs:119`
- `function` `language_key` - `crates/anvil-core/src/duplication/lines.rs:132`
- `function` `is_trivial` - `crates/anvil-core/src/duplication/lines.rs:148`
- `function` `is_substantial` - `crates/anvil-core/src/duplication/lines.rs:157`
- `function` `in_ranges` - `crates/anvil-core/src/duplication/lines.rs:164`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
