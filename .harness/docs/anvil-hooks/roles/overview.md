---
type: Code Module
title: roles
description: "6 source files, 14 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:13.085Z"
x-anvil-paths:
  - crates/anvil-hooks/src/roles/**
  - crates/anvil-hooks/src/roles.rs
x-anvil-synced-commit: db88ea78dc1b
---
# roles

## Purpose

6 source files, 14 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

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
- `function` `clean` - `crates/anvil-hooks/src/roles/writes.rs:29`
- `function` `is_discard` - `crates/anvil-hooks/src/roles/writes.rs:48`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
