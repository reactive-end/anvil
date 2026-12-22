---
type: Code Module
title: git
description: "Fast, batched Git queries for checks: repository root, working-tree status, per-file diffs, and the line ranges the pending change touched."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:41.792Z"
sources:
  - id: git
    resource: "../../../../crates/anvil-core/src/git/"
    title: crates/anvil-core/src/git/**
    last_modified: "2026-11-30T02:19:03-04:00"
  - id: git.rs
    resource: "../../../../crates/anvil-core/src/git.rs"
    title: crates/anvil-core/src/git.rs
    last_modified: "2026-11-30T02:19:03-04:00"
x-anvil-paths:
  - crates/anvil-core/src/git/**
  - crates/anvil-core/src/git.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 7aa34d8371b68841
---

# Purpose

Checks need to know what changed, often for hundreds of files; batching the queries keeps that to a few `git` calls, and a pure-Rust root walk avoids one call entirely.

# Responsibilities

Fast, batched Git queries: repository root, working-tree status, per-file diffs, and the lines
the pending change touched (`line_changes`: added ranges plus the points where it removed lines,
untracked files counting as fully added). It does not judge the change; checks do.

# Public interface

<!-- anvil:outline:start -->
- `class` `DiffScope` - `crates/anvil-core/src/git.rs:19`
- `class` `WorkingTreeStatus` - `crates/anvil-core/src/git.rs:28`
- `function` `repo_root` - `crates/anvil-core/src/git.rs:36`
- `function` `current_branch` - `crates/anvil-core/src/git.rs:80`
- `function` `head_commit` - `crates/anvil-core/src/git.rs:92`
- `function` `working_tree_status` - `crates/anvil-core/src/git.rs:98`
- `function` `changed_files` - `crates/anvil-core/src/git.rs:136`
- `function` `file_diff` - `crates/anvil-core/src/git.rs:174`
- `function` `all_diff` - `crates/anvil-core/src/git.rs:183`
- `function` `staged_content` - `crates/anvil-core/src/git.rs:196`
- `function` `pending_diffs` - `crates/anvil-core/src/git.rs:219`
- `function` `new_file_diff` - `crates/anvil-core/src/git.rs:231`
- `function` `added_line_ranges` - `crates/anvil-core/src/git.rs:251`
- `function` `line_changes` - `crates/anvil-core/src/git.rs:256`
- `function` `run_git_unquoted` - `crates/anvil-core/src/git.rs:287`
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

# Invariants

- One `git diff` call serves every file; paths are repository-relative with `/` separators.
- A removal point is the new-side line the removed lines follow (`0` before the first line),
  also for `-U0` hunks whose header names the line before the gap (`+6,0`).
- `added_line_ranges` equals `line_changes(...).added`.
- Staged content is decoded with `fs_util::decode_source`, like files on disk.

# Dependencies

The `git` executable on the PATH.

# Related

- [duplication](../duplication/overview.md)
- [review_gate](../review_gate/overview.md)
