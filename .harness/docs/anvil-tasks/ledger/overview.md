---
type: Code Module
title: ledger
description: "4 source files, 33 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:31:44.378Z"
x-anvil-paths:
  - crates/anvil-tasks/src/ledger/**
  - crates/anvil-tasks/src/ledger.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: 963e30a012d5b117
---
# ledger

## Purpose

4 source files, 33 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `function` `tasks_root` - `crates/anvil-tasks/src/ledger.rs:29`
- `function` `task_dir` - `crates/anvil-tasks/src/ledger.rs:34`
- `function` `sanitize_group_name` - `crates/anvil-tasks/src/ledger.rs:45`
- `function` `validate_task_id_path` - `crates/anvil-tasks/src/ledger.rs:62`
- `function` `start_task` - `crates/anvil-tasks/src/ledger.rs:84`
- `function` `start_task_as` - `crates/anvil-tasks/src/ledger.rs:90`
- `function` `start_task_with_id` - `crates/anvil-tasks/src/ledger.rs:95`
- `function` `start_task_in_group` - `crates/anvil-tasks/src/ledger.rs:105`
- `function` `create_task_meta_in_group` - `crates/anvil-tasks/src/ledger.rs:127`
- `function` `append_entry` - `crates/anvil-tasks/src/ledger.rs:161`
- `function` `append_entry_as` - `crates/anvil-tasks/src/ledger.rs:173`
- `function` `append_entry_with_evidence` - `crates/anvil-tasks/src/ledger.rs:185`
- `function` `append_entry_with_details` - `crates/anvil-tasks/src/ledger.rs:211`
- `function` `write_task_plan` - `crates/anvil-tasks/src/ledger.rs:268`
- `function` `discover_task_dirs` - `crates/anvil-tasks/src/ledger.rs:286`
- `function` `list_task_groups` - `crates/anvil-tasks/src/ledger.rs:316`
- `function` `list_tasks` - `crates/anvil-tasks/src/ledger.rs:342`
- `function` `shared_lock_path` - `crates/anvil-tasks/src/ledger/git_ids.rs:24`
- `function` `other_worktrees` - `crates/anvil-tasks/src/ledger/git_ids.rs:32`
- `function` `max_seq_on_branches` - `crates/anvil-tasks/src/ledger/git_ids.rs:47`
- `function` `compare_task_ids` - `crates/anvil-tasks/src/ledger/ids.rs:6`
- `function` `split_group_and_code` - `crates/anvil-tasks/src/ledger/ids.rs:23`
- `function` `split_id_prefix_num` - `crates/anvil-tasks/src/ledger/ids.rs:30`
- `function` `resolve_new_task_id` - `crates/anvil-tasks/src/ledger/ids.rs:40`
- `function` `next_sequential_task_id` - `crates/anvil-tasks/src/ledger/ids.rs:62`
- `function` `next_sequential_task_id_in` - `crates/anvil-tasks/src/ledger/ids.rs:69`
- `function` `parse_short_seq_id` - `crates/anvil-tasks/src/ledger/ids.rs:106`
- `function` `sanitize_explicit_id` - `crates/anvil-tasks/src/ledger/ids.rs:113`
- `function` `migrate_legacy_task_ids` - `crates/anvil-tasks/src/ledger/migrate.rs:6`
- `function` `update_active_task_after_migration` - `crates/anvil-tasks/src/ledger/migrate.rs:31`
- `function` `collect_legacy_metas` - `crates/anvil-tasks/src/ledger/migrate.rs:44`
- `function` `is_legacy_task_id` - `crates/anvil-tasks/src/ledger/migrate.rs:60`
- `function` `migrate_one_legacy_dir` - `crates/anvil-tasks/src/ledger/migrate.rs:73`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
