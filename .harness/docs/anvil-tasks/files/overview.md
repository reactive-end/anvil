---
type: Code Module
title: files
description: "2 source files, 5 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:16.883Z"
x-anvil-paths:
  - crates/anvil-tasks/src/files/**
  - crates/anvil-tasks/src/files.rs
x-anvil-synced-commit: db88ea78dc1b
---
# files

## Purpose

2 source files, 5 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `function` `is_project_file` - `crates/anvil-tasks/src/files.rs:18`
- `function` `is_git_ignored` - `crates/anvil-tasks/src/files.rs:28`
- `function` `without_ignored` - `crates/anvil-tasks/src/files.rs:34`
- `function` `review_files` - `crates/anvil-tasks/src/files.rs:71`
- `function` `collect_task_files` - `crates/anvil-tasks/src/files.rs:83`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
