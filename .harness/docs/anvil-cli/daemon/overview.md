---
type: Code Module
title: daemon
description: "3 source files, 11 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:06.416Z"
x-anvil-paths:
  - crates/anvil-cli/src/daemon/**
  - crates/anvil-cli/src/daemon.rs
x-anvil-synced-commit: db88ea78dc1b
---
# daemon

## Purpose

3 source files, 11 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `protocol` - `crates/anvil-cli/src/daemon.rs:3`
- `module` `server` - `crates/anvil-cli/src/daemon.rs:4`
- `function` `state_path` - `crates/anvil-cli/src/daemon.rs:15`
- `function` `read_state` - `crates/anvil-cli/src/daemon.rs:20`
- `function` `remove_state` - `crates/anvil-cli/src/daemon.rs:26`
- `function` `try_request` - `crates/anvil-cli/src/daemon.rs:32`
- `class` `DaemonState` - `crates/anvil-cli/src/daemon/protocol.rs:10`
- `class` `DaemonEnvelope` - `crates/anvil-cli/src/daemon/protocol.rs:19`
- `class` `DaemonRequest` - `crates/anvil-cli/src/daemon/protocol.rs:27`
- `class` `DaemonResponse` - `crates/anvil-cli/src/daemon/protocol.rs:40`
- `function` `run_foreground` - `crates/anvil-cli/src/daemon/server.rs:41`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
