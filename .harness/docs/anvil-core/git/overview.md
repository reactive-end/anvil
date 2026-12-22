---
type: Code Module
title: git
description: "Fast, batched Git queries for checks: repository root, working-tree status, per-file diffs, and the line ranges the pending change touched."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:10.879Z"
sources:
  - id: git
    resource: "../../../../crates/anvil-core/src/git/"
    title: crates/anvil-core/src/git/**
    last_modified: "2026-11-30T02:19:03-04:00"
  - id: git.rs
    resource: "../../../../crates/anvil-core/src/git.rs"
    title: crates/anvil-core/src/git.rs
    last_modified: "2026-12-21T19:22:56-04:00"
x-anvil-paths:
  - crates/anvil-core/src/git/**
  - crates/anvil-core/src/git.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 133d356aa0a91fe3
---

# Purpose

Checks need to know what changed, often for hundreds of files; batching the queries keeps that to a few `git` calls, and a pure-Rust root walk avoids one call entirely.

# Responsibilities

Fast, batched Git queries: repository root, working-tree status, per-file diffs, and the lines
the pending change touched (`line_changes`: added ranges plus the points where it removed lines,
untracked files counting as fully added). `commit_times` reads when each file was committed from one
`git log`, and `base_checkout` gives a throwaway checkout of an earlier commit. It does not judge the change; checks do.

# Public interface

<!-- anvil:outline:start -->
- `module` `base_checkout` - `crates/anvil-core/src/git.rs:3`
- `class` `DiffScope` - `crates/anvil-core/src/git.rs:24`
- `class` `WorkingTreeStatus` - `crates/anvil-core/src/git.rs:33`
- `function` `repo_root` - `crates/anvil-core/src/git.rs:41`
- `function` `current_branch` - `crates/anvil-core/src/git.rs:85`
- `function` `head_commit` - `crates/anvil-core/src/git.rs:97`
- `function` `working_tree_status` - `crates/anvil-core/src/git.rs:103`
- `function` `changed_files` - `crates/anvil-core/src/git.rs:141`
- `function` `file_diff` - `crates/anvil-core/src/git.rs:179`
- `function` `all_diff` - `crates/anvil-core/src/git.rs:188`
- `function` `staged_content` - `crates/anvil-core/src/git.rs:201`
- `function` `pending_diffs` - `crates/anvil-core/src/git.rs:223`
- `function` `new_file_diff` - `crates/anvil-core/src/git.rs:229`
- `function` `added_line_ranges` - `crates/anvil-core/src/git.rs:249`
- `function` `line_changes` - `crates/anvil-core/src/git.rs:254`
- `function` `run_git_unquoted` - `crates/anvil-core/src/git.rs:272`
- `class` `BaseCheckout` - `crates/anvil-core/src/git/base_checkout.rs:15`
- `method` `create` - `crates/anvil-core/src/git/base_checkout.rs:21`
- `method` `dir` - `crates/anvil-core/src/git/base_checkout.rs:41`
- `function` `original_of` - `crates/anvil-core/src/git/base_checkout.rs:58`
- `class` `ChangeSet` - `crates/anvil-core/src/git/change_set.rs:18`
- `class` `ChangedPaths` - `crates/anvil-core/src/git/change_set.rs:30`
- `method` `since` - `crates/anvil-core/src/git/change_set.rs:38`
- `method` `paths` - `crates/anvil-core/src/git/change_set.rs:62`
- `method` `tracked_diffs` - `crates/anvil-core/src/git/change_set.rs:94`
- `method` `diffs` - `crates/anvil-core/src/git/change_set.rs:104`
- `method` `line_changes` - `crates/anvil-core/src/git/change_set.rs:115`
- `class` `CommitTimes` - `crates/anvil-core/src/git/commit_times.rs:11`
- `function` `commit_times` - `crates/anvil-core/src/git/commit_times.rs:17`
- `function` `batched_working_tree_diffs` - `crates/anvil-core/src/git/diff.rs:11`
- `function` `batched_staged_diffs` - `crates/anvil-core/src/git/diff.rs:23`
- `function` `batched_diffs_since` - `crates/anvil-core/src/git/diff.rs:29`
- `typealias` `AddedLines` - `crates/anvil-core/src/git/diff.rs:94`
- `function` `parse_added_lines` - `crates/anvil-core/src/git/diff.rs:97`
- `function` `added_lines_of` - `crates/anvil-core/src/git/diff.rs:102`
- `typealias` `RemovedAt` - `crates/anvil-core/src/git/diff.rs:108`
- `class` `LineChanges` - `crates/anvil-core/src/git/diff.rs:112`
- `method` `touches` - `crates/anvil-core/src/git/diff.rs:120`
- `function` `line_changes_of` - `crates/anvil-core/src/git/diff.rs:130`
<!-- anvil:outline:end -->

# Invariants

- One `git diff` call serves every file; paths are repository-relative with `/` separators.
- A removal point is the new-side line the removed lines follow (`0` before the first line),
  also for `-U0` hunks whose header names the line before the gap (`+6,0`).
- `added_line_ranges` equals `line_changes(...).added`.
- Staged content is decoded with `fs_util::decode_source`, like files on disk.
- `ChangeSet` names what is judged: the uncommitted change, the staged one, or everything since a
  commit. A base this clone lacks, or shares no history with, is an error, never an empty change.
- A `BaseCheckout` is a detached worktree under `.harness/.state/base/` that goes away when dropped.
  `original_of` maps a folder in it to the repository's, where the installed tools are.

# Dependencies

The `git` executable on the PATH.

# Related

- [duplication](../duplication/overview.md)
- [review_gate](../review_gate/overview.md)
