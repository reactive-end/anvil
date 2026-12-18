---
type: Code Module
title: roles
description: "Role enforcement in orchestrator mode: the orchestrator inspects and judges, executors write only inside the scope of their brief."
status: draft
generated:
  by: anvil/0.14.4
  at: "2026-12-18T13:51:23.282Z"
sources:
  - id: roles
    resource: "../../../../crates/anvil-hooks/src/roles/"
    title: crates/anvil-hooks/src/roles/**
    last_modified: "2026-12-15T00:41:45-04:00"
  - id: roles.rs
    resource: "../../../../crates/anvil-hooks/src/roles.rs"
    title: crates/anvil-hooks/src/roles.rs
    last_modified: "2026-12-12T13:46:43-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/roles/**
  - crates/anvil-hooks/src/roles.rs
x-anvil-synced-commit: 81797b0768fb
x-anvil-synced-digest: 4778ed7bcde091a8
---

# Purpose

Orchestrator mode only works if the roles hold; this module decides, for each tool call, whether the calling role may make it.

# Responsibilities

- `roles.rs`: the decision per role and tool.
- `writes`: the paths a shell command visibly writes, resolved against the directories it `cd`s into; `with_directories` pairs each invocation with that directory, which the commit intent check also uses.
- Orchestrator mode is read from the session's project (`payload::session_root`: the folder the host opened, else `cwd`) or the repository the call was routed to, so a `cd` into one repository of an umbrella folder does not turn the roles off.
- `cmdlets`: the path operands of PowerShell cmdlets that write files.
- `orchestrator_cmds`: the `git` and `gh` operations reserved to the orchestrator (staging, committing, publishing).

# Public interface

<!-- anvil:outline:start -->
- `module` `orchestrator_cmds` - `crates/anvil-hooks/src/roles.rs:23`
- `module` `writes` - `crates/anvil-hooks/src/roles.rs:24`
- `constant` `AGY_SCOPE_ENV` - `crates/anvil-hooks/src/roles.rs:27`
- `function` `check_roles` - `crates/anvil-hooks/src/roles.rs:51`
- `function` `mode_reminder` - `crates/anvil-hooks/src/roles.rs:64`
- `function` `check_mode_off` - `crates/anvil-hooks/src/roles.rs:82`
- `function` `agy_scope` - `crates/anvil-hooks/src/roles.rs:190`
- `function` `check_agy_executor` - `crates/anvil-hooks/src/roles.rs:202`
- `function` `powershell_writes` - `crates/anvil-hooks/src/roles/cmdlets.rs:42`
- `function` `is_orchestrator_git` - `crates/anvil-hooks/src/roles/orchestrator_cmds.rs:34`
- `function` `is_orchestrator_gh` - `crates/anvil-hooks/src/roles/orchestrator_cmds.rs:58`
- `function` `written_paths` - `crates/anvil-hooks/src/roles/writes.rs:15`
- `function` `with_directories` - `crates/anvil-hooks/src/roles/writes.rs:26`
- `function` `clean` - `crates/anvil-hooks/src/roles/writes.rs:40`
- `function` `is_discard` - `crates/anvil-hooks/src/roles/writes.rs:59`
<!-- anvil:outline:end -->

# Invariants

- An executor never writes outside its `SCOPE:` paths, and never commits or manages tasks. A write outside the repository is allowed only into a linked git worktree file or folder its scope names (or a scratch path); the worktrees are looked up only when a brief names such a path.
- A write the command text cannot show (an unexpanded variable, a program writing on its own) is not checked statically; the review catches it.

# Dependencies

[shell](../shell/overview.md), `anvil-core` (the orchestrator-mode state), and `anvil-adapters`.

# Related

- [roles_shell](../roles_shell/overview.md)
- [orchestrator_mode](../../anvil-core/orchestrator_mode/overview.md)
