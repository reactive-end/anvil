---
type: Code Module
title: roles_shell
description: "Shell policies of orchestrator mode: an allowlist of inspection commands for the orchestrator and a denylist of the commands executors may not run."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:46.836Z"
sources:
  - id: roles_shell
    resource: "../../../../crates/anvil-hooks/src/roles_shell/"
    title: crates/anvil-hooks/src/roles_shell/**
    last_modified: "2026-12-12T18:46:45-04:00"
  - id: roles_shell.rs
    resource: "../../../../crates/anvil-hooks/src/roles_shell.rs"
    title: crates/anvil-hooks/src/roles_shell.rs
    last_modified: "2026-12-12T18:59:54-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/roles_shell/**
  - crates/anvil-hooks/src/roles_shell.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 12b4a85d44f0fe35
---

# Purpose

The orchestrator must be able to read and verify freely without writing; executors must be able to build and test without taking over the orchestrator's decisions.

# Responsibilities

- `why_not_read_only`: explains why a command is not a pure inspection or verification command.
- `why_not_executor`: explains why an executor may not run a command.
- Recognizes `anvil` subcommands that change state (the guard, `docs verify`) and those that only print (`--help`).
- `anvil brief on|off` is the orchestrator's to run (it is the one replying to the person) and reserved from executors; `anvil brief status` is open to both.
- `anvil pin` changes and `anvil loop init|run|stop` are reserved from executors (`pin list`, `loop status|list` stay open); `anvil ratchet retire|renew`, like `promote`, are the person's decisions and reserved for both roles.

# Public interface

<!-- anvil:outline:start -->
- `function` `why_not_read_only` - `crates/anvil-hooks/src/roles_shell.rs:113`
- `function` `why_not_executor` - `crates/anvil-hooks/src/roles_shell.rs:129`
- `class` `AnvilArgs` - `crates/anvil-hooks/src/roles_shell.rs:220`
- `function` `anvil_subcommand` - `crates/anvil-hooks/src/roles_shell.rs:229`
- `function` `is_inspector` - `crates/anvil-hooks/src/roles_shell.rs:269`
<!-- anvil:outline:end -->

# Invariants

- `anvil docs verify` and changes to the security guard are never allowed to an agent role.
- An unknown flag before an `anvil` subcommand cannot hide it.

# Dependencies

Used by [roles](../roles/overview.md).

# Related

- [roles](../roles/overview.md)
