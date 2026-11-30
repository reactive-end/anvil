---
type: Code Module
title: git
description: "2 source files, 19 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:24:54.686Z"
x-anvil-paths:
  - crates/anvil-core/src/git/**
  - crates/anvil-core/src/git.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: f72aa77528c9f835
---
# git

## Purpose

2 source files, 19 exported symbols.

## Responsibilities

Fast, batched Git queries: repository root, working-tree status, per-file diffs, and the lines
the pending change touched (`line_changes`: added ranges plus the points where it removed lines,
untracked files counting as fully added). It does not judge the change; checks do.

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
- `typealias` `RemovedAt` - `crates/anvil-core/src/git/diff.rs:102`
- `class` `LineChanges` - `crates/anvil-core/src/git/diff.rs:106`
- `method` `touches` - `crates/anvil-core/src/git/diff.rs:114`
- `function` `line_changes_of` - `crates/anvil-core/src/git/diff.rs:124`
<!-- anvil:outline:end -->

## Invariants

- One `git diff` call serves every file; paths are repository-relative with `/` separators.
- A removal point is the new-side line the removed lines follow (`0` before the first line),
  also for `-U0` hunks whose header names the line before the gap (`+6,0`).
- `added_line_ranges` equals `line_changes(...).added`.

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
