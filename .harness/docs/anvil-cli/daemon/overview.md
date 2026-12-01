---
type: Code Module
title: daemon
description: Resident local daemon that keeps the code graph hot in memory and answers the CLI over newline-delimited JSON on TCP.
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:16.426Z"
sources:
  - id: daemon
    resource: "../../../../crates/anvil-cli/src/daemon/"
    title: crates/anvil-cli/src/daemon/**
    last_modified: "2026-11-29T11:18:41-04:00"
  - id: daemon.rs
    resource: "../../../../crates/anvil-cli/src/daemon.rs"
    title: crates/anvil-cli/src/daemon.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-cli/src/daemon/**
  - crates/anvil-cli/src/daemon.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Loading and updating the graph on every command costs time; the daemon holds a `CodeGraphEngine` in RAM so graph queries and incremental updates answer in milliseconds.

# Responsibilities

- `daemon.rs`: client helpers and the daemon's state files (`anvil daemon start|stop|status`).
- `server`: the TCP server around the in-memory engine.
- `protocol`: the newline-delimited JSON requests and replies.

# Public interface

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

# Invariants

- The daemon is an accelerator: commands work without it by loading the graph from disk.

# Dependencies

`anvil-graph` (the engine) and `anvil-core`.

# Related

- [commands](../commands/overview.md)
- [builder](../../anvil-graph/builder/overview.md)
