---
type: Code Module
title: tools_tasks
description: "The task_* MCP tools: start, update, finish, record, skip, resume, list and read the tasks of the ledger."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:16.007Z"
sources:
  - id: tools_tasks.rs
    resource: "../../../../crates/anvil-mcp/src/tools_tasks.rs"
    title: crates/anvil-mcp/src/tools_tasks.rs
    last_modified: "2026-12-21T19:22:56-04:00"
x-anvil-paths:
  - crates/anvil-mcp/src/tools_tasks.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 5a1aad5abdf0e81b
---

# Purpose

An agent keeps its task record through the same ledger the CLI writes, so a crash or a compaction loses nothing and the next session resumes from it.

# Responsibilities

- One handler per tool: `task_start`, `task_update`, `task_done`, `task_record`, `task_skip`, `task_resume`, `task_list`, `task_get`.
- `task_done` and `task_record` also save the work record in memory and return the docs work left (`docs`).
- `task_start` and `task_done` add `verify_hint` when the task has no `verify` command, closes without that command having passed, or closes with neither a command nor evidence.
- Not responsible for the ledger's rules: `anvil-tasks` owns them.

# Public interface

<!-- anvil:outline:start -->
- `function` `call_task_tool` - `crates/anvil-mcp/src/tools_tasks.rs:21`
<!-- anvil:outline:end -->

# Invariants

- Closing a task goes through the review gate first (orchestrator mode).
- The hints inform; they never block.
- `verify` given to `task_start` is kept for a new task and for an existing one.

# Dependencies

`anvil-tasks` for the ledger, `anvil-memory` for the work record, `anvil-docs` for the follow-up.

# Related

- [protocol](../protocol/overview.md)
- [ledger](../../anvil-tasks/ledger/overview.md)
