---
type: Code Module
title: files
description: "Resolves which project files belong to a task, instead of attributing the whole dirty working tree to it."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:29.735Z"
sources:
  - id: files
    resource: "../../../../crates/anvil-tasks/src/files/"
    title: crates/anvil-tasks/src/files/**
    last_modified: "2026-11-27T14:06:12-04:00"
  - id: files.rs
    resource: "../../../../crates/anvil-tasks/src/files.rs"
    title: crates/anvil-tasks/src/files.rs
    last_modified: "2026-11-27T14:06:12-04:00"
x-anvil-paths:
  - crates/anvil-tasks/src/files/**
  - crates/anvil-tasks/src/files.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Several tasks and people share one working tree; reviews and records need the files of this task only.

# Responsibilities

- `collect_task_files` and `review_files`: the files recorded for a task, plus explicit ones.
- `is_project_file`, `without_ignored`: leave out Anvil's own state and git-ignored paths.

# Public interface

<!-- anvil:outline:start -->
- `function` `is_project_file` - `crates/anvil-tasks/src/files.rs:18`
- `function` `is_git_ignored` - `crates/anvil-tasks/src/files.rs:28`
- `function` `without_ignored` - `crates/anvil-tasks/src/files.rs:34`
- `function` `review_files` - `crates/anvil-tasks/src/files.rs:71`
- `function` `collect_task_files` - `crates/anvil-tasks/src/files.rs:83`
<!-- anvil:outline:end -->

# Invariants

- Git-ignored paths never count as task files.

# Dependencies

The active task, builder, and curation of `anvil-tasks`, and `anvil-core`.

# Related

- [ledger](../ledger/overview.md)
- [review_gate](../../anvil-core/review_gate/overview.md)
