---
type: Code Module
title: orchestrator_mode
description: "The local orchestrator-mode switch and the file scopes delegated to executors, with a check for scopes that could touch the same file."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:19.501Z"
sources:
  - id: orchestrator_mode
    resource: "../../../../crates/anvil-core/src/orchestrator_mode/"
    title: crates/anvil-core/src/orchestrator_mode/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: orchestrator_mode.rs
    resource: "../../../../crates/anvil-core/src/orchestrator_mode.rs"
    title: crates/anvil-core/src/orchestrator_mode.rs
    last_modified: "2026-11-30T02:19:14-04:00"
x-anvil-paths:
  - crates/anvil-core/src/orchestrator_mode/**
  - crates/anvil-core/src/orchestrator_mode.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

In orchestrator mode the main agent plans and reviews while executors write; this module records whether the mode is on and which paths each executor may change, so the hooks can enforce it.

# Responsibilities

- Reads and writes the mode switch and the delegated scopes.
- `overlap`: decides whether two delegated scopes can touch the same file (used to refuse a brief that overlaps a running executor).
- `worktrees`: lists the linked git worktrees of the workspace's repositories from `.git/worktrees/*/gitdir` (no `git` call) and turns scope entries and write targets outside the repository into comparable path keys; `parse_scope_in` accepts an entry strictly inside one of them.

# Public interface

<!-- anvil:outline:start -->
- `class` `Announcement` - `crates/anvil-core/src/orchestrator_mode.rs:52`
- `function` `is_enabled` - `crates/anvil-core/src/orchestrator_mode.rs:60`
- `function` `next_announcement` - `crates/anvil-core/src/orchestrator_mode.rs:66`
- `function` `set_enabled` - `crates/anvil-core/src/orchestrator_mode.rs:80`
- `function` `record_spawn` - `crates/anvil-core/src/orchestrator_mode.rs:89`
- `function` `recent_spawns` - `crates/anvil-core/src/orchestrator_mode.rs:103`
- `function` `parse_scope` - `crates/anvil-core/src/orchestrator_mode.rs:116`
- `function` `grant_scope` - `crates/anvil-core/src/orchestrator_mode.rs:140`
- `function` `granted_scope` - `crates/anvil-core/src/orchestrator_mode.rs:156`
- `function` `scope_allows` - `crates/anvil-core/src/orchestrator_mode.rs:167`
- `function` `overlapping_entry` - `crates/anvil-core/src/orchestrator_mode/overlap.rs:9`
<!-- anvil:outline:end -->

# Invariants

- Only the user turns the mode off; agents cannot.
- Two executors never hold overlapping scopes at the same time.
- A scope entry is a repository-relative path, or a path strictly inside a linked git worktree (kept as its absolute path key); the repository root, a whole worktree, and any other outside path stay unbounded and refused.

# Dependencies

`fs_util` for the state files and the glob matching shared with `ratchet`.

# Related

- [review_gate](../review_gate/overview.md)
- [roles](../../anvil-hooks/roles/overview.md)
