---
type: Code Module
title: git
description: "2 source files, 19 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:08.549Z"
x-anvil-paths:
  - crates/anvil-core/src/git/**
  - crates/anvil-core/src/git.rs
x-anvil-synced-commit: db88ea78dc1b
---
# git

## Purpose

2 source files, 19 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `DiffScope` - `crates/anvil-core/src/git.rs:18`
- `class` `WorkingTreeStatus` - `crates/anvil-core/src/git.rs:27`
- `function` `repo_root` - `crates/anvil-core/src/git.rs:35`
- `function` `current_branch` - `crates/anvil-core/src/git.rs:79`
- `function` `head_commit` - `crates/anvil-core/src/git.rs:91`
- `function` `working_tree_status` - `crates/anvil-core/src/git.rs:97`
- `function` `changed_files` - `crates/anvil-core/src/git.rs:135`
- `function` `file_diff` - `crates/anvil-core/src/git.rs:173`
- `function` `all_diff` - `crates/anvil-core/src/git.rs:182`
- `function` `staged_content` - `crates/anvil-core/src/git.rs:195`
- `function` `pending_diffs` - `crates/anvil-core/src/git.rs:218`
- `function` `new_file_diff` - `crates/anvil-core/src/git.rs:230`
- `function` `added_line_ranges` - `crates/anvil-core/src/git.rs:250`
- `function` `run_git_unquoted` - `crates/anvil-core/src/git.rs:281`
- `function` `batched_working_tree_diffs` - `crates/anvil-core/src/git/diff.rs:11`
- `function` `batched_staged_diffs` - `crates/anvil-core/src/git/diff.rs:23`
- `typealias` `AddedLines` - `crates/anvil-core/src/git/diff.rs:88`
- `function` `parse_added_lines` - `crates/anvil-core/src/git/diff.rs:91`
- `function` `added_lines_of` - `crates/anvil-core/src/git/diff.rs:96`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
