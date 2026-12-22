---
type: Code Module
title: ledger
description: "Conflict-free task ledger under `.harness/tasks/<id>/`: per-author entries, sequential id allocation across worktrees, and migration of legacy ids."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:17.356Z"
sources:
  - id: ledger
    resource: "../../../../crates/anvil-tasks/src/ledger/"
    title: crates/anvil-tasks/src/ledger/**
    last_modified: "2026-11-29T11:18:42-04:00"
  - id: ledger.rs
    resource: "../../../../crates/anvil-tasks/src/ledger.rs"
    title: crates/anvil-tasks/src/ledger.rs
    last_modified: "2026-12-01T16:51:17-04:00"
  - id: verification.rs
    resource: "../../../../crates/anvil-tasks/src/verification.rs"
    title: crates/anvil-tasks/src/verification.rs
    last_modified: "2026-12-21T19:22:56-04:00"
x-anvil-paths:
  - crates/anvil-tasks/src/ledger/**
  - crates/anvil-tasks/src/ledger.rs
  - crates/anvil-tasks/src/verification.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 287b447e0d67e561
---

# Purpose

Tasks are recorded in Git by several people and agents at once; one file per entry avoids merge conflicts, and a shared lock keeps ids unique.

By default the ledger is local to each clone: `anvil sync` lists `.harness/tasks/` and `tasks.json` in the `# anvil:local` block of `.gitignore` (see [sync](../../anvil-adapters/sync/overview.md)), so teammates never merge each other's tasks. A team that sets `share.tasks: true` commits it again, and then the per-author entries, the lock, and the `tasks.json` merge driver keep concurrent writers apart. Because memory stays shared while ids are only unique per clone, the work record a closed task saves is keyed `session:task:<id>@<author>` (`session:task:<id>` when tasks are shared).

# Responsibilities

- `ledger.rs`: task operations (start, update, done, resume, record, skip).
- `ids`: ordering, sequential and grouped allocation, and validation of explicit ids.
- `git_ids`: ids known to other worktrees and committed branches, and the lock that serializes allocation.
- `migrate`: legacy ids to short sequential codes.
- `verification.rs`: the evidence `anvil tasks verify --record` writes, and what is said about a
  task's check: a hint when it starts without a `verify` command or closes with neither a command nor
  evidence. `verify_runs.json` remembers the content of the files at each run.

# Public interface

<!-- anvil:outline:start -->
- `function` `tasks_root` - `crates/anvil-tasks/src/ledger.rs:29`
- `function` `task_dir` - `crates/anvil-tasks/src/ledger.rs:34`
- `function` `sanitize_group_name` - `crates/anvil-tasks/src/ledger.rs:45`
- `function` `validate_task_id_path` - `crates/anvil-tasks/src/ledger.rs:62`
- `function` `start_task` - `crates/anvil-tasks/src/ledger.rs:84`
- `function` `start_task_as` - `crates/anvil-tasks/src/ledger.rs:90`
- `function` `start_task_with_id` - `crates/anvil-tasks/src/ledger.rs:95`
- `function` `start_task_in_group` - `crates/anvil-tasks/src/ledger.rs:105`
- `function` `create_task_meta_in_group` - `crates/anvil-tasks/src/ledger.rs:128`
- `function` `append_entry` - `crates/anvil-tasks/src/ledger.rs:162`
- `function` `append_entry_as` - `crates/anvil-tasks/src/ledger.rs:174`
- `function` `append_entry_with_evidence` - `crates/anvil-tasks/src/ledger.rs:186`
- `function` `append_entry_with_details` - `crates/anvil-tasks/src/ledger.rs:213`
- `function` `write_task_plan` - `crates/anvil-tasks/src/ledger.rs:271`
- `function` `discover_task_dirs` - `crates/anvil-tasks/src/ledger.rs:289`
- `function` `list_task_groups` - `crates/anvil-tasks/src/ledger.rs:319`
- `function` `list_tasks` - `crates/anvil-tasks/src/ledger.rs:345`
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
- `class` `CheckState` - `crates/anvil-tasks/src/verification.rs:37`
- `function` `run_evidence` - `crates/anvil-tasks/src/verification.rs:49`
- `function` `record_run` - `crates/anvil-tasks/src/verification.rs:54`
- `function` `check_state` - `crates/anvil-tasks/src/verification.rs:75`
- `function` `closing_evidence` - `crates/anvil-tasks/src/verification.rs:106`
- `function` `record_start_details` - `crates/anvil-tasks/src/verification.rs:133`
- `function` `start_hint` - `crates/anvil-tasks/src/verification.rs:153`
- `function` `close_hint` - `crates/anvil-tasks/src/verification.rs:164`
<!-- anvil:outline:end -->

# Invariants

- Two worktrees never allocate the same id: allocation holds a shared lock and sees ids on other branches.
- Entries are append-only files per author, so concurrent writers do not conflict.
- One task at a time: starting a task (new or existing) is refused while another is still in progress; continuing the active one is allowed.
- Every close (`task_done`, `task_update` to done, `tasks verify --record`) passes the orchestrator-mode review gate, and a done `task_record` with changed files is refused in that mode.
- A task's verify command can change after creation: the newest entry with `verify` wins over `meta.json`, which never changes.
- A task with a verify command closes only on a pass whose files have not changed since, or with evidence
  stated on closing, which the record then marks as such.

# Dependencies

The identity, model, and progress of `anvil-tasks`, and `anvil-core`.

# Related

- [files](../files/overview.md)
