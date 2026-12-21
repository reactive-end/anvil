---
type: Code Module
title: duplication
description: "Tier 0 check that rejects windows of added lines already present elsewhere in the repository, unless waived with `anvil-allow(duplication)`."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:40.855Z"
sources:
  - id: duplication
    resource: "../../../../crates/anvil-core/src/duplication/"
    title: crates/anvil-core/src/duplication/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: duplication.rs
    resource: "../../../../crates/anvil-core/src/duplication.rs"
    title: crates/anvil-core/src/duplication.rs
    last_modified: "2026-11-30T02:19:03-04:00"
x-anvil-paths:
  - crates/anvil-core/src/duplication/**
  - crates/anvil-core/src/duplication.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: ef1788f87bddfc0a
---

# Purpose

Copy-pasted code is a common agent shortcut; catching it at commit time keeps one implementation per behaviour.

# Responsibilities

- Scans the lines the pending change adds and looks for the same normalized window in other files.
- `lines`: normalization, triviality filtering, and which paths are eligible.

# Public interface

<!-- anvil:outline:start -->
- `constant` `RULE` - `crates/anvil-core/src/duplication.rs:19`
- `function` `check_added_duplication` - `crates/anvil-core/src/duplication.rs:42`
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

# Invariants

- Only added lines are judged; existing duplication is not reported.
- A window counts only when at least three quarters of its lines carry logic; imports, single tokens, and punctuation are trivial.

# Dependencies

[git](../git/overview.md) for the added lines, plus `sonar` and `test_tampering` helpers.

# Related

- [git](../git/overview.md)
- [diff_classifier](../diff_classifier/overview.md)
