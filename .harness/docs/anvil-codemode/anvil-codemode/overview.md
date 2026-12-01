---
type: Code Module
title: anvil-codemode
description: "Boa-based JavaScript sandbox for Code Mode: agent scripts call allowlisted tools under call, loop, recursion, time, memory, and output budgets, in a killable worker process."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:17.018Z"
sources:
  - id: src
    resource: "../../../../crates/anvil-codemode/src/"
    title: crates/anvil-codemode/src/**
    last_modified: "2026-11-30T02:19:15-04:00"
x-anvil-paths:
  - crates/anvil-codemode/src/**
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

An agent that composes several tool calls in one script saves round trips and context; this crate runs such scripts safely, with no file system or network access of their own.

# Responsibilities

Runs agent-written JavaScript (MCP `code_exec`, the proxy) in a Boa sandbox with no file system
or network: only the allowlisted tools, reached through the host's `ToolDispatcher`, under call,
loop, recursion, timeout, memory and output budgets. It does not decide which tools are safe;
callers pass the allowlist.

When the host binary registers itself with `use_worker_process` (the `anvil` binary does at
start-up), each script runs in a child process (`anvil __codemode-worker`) that talks line JSON
to the host: one request, a `call` line per tool call, a final `done` line. Otherwise the script
runs on a thread of the caller's process (library tests, embedders).

# Public interface

<!-- anvil:outline:start -->
- `interface` `ToolDispatcher` - `crates/anvil-codemode/src/lib.rs:27`
- `method` `call` - `crates/anvil-codemode/src/lib.rs:28`
- `class` `CodeModePolicy` - `crates/anvil-codemode/src/lib.rs:33`
- `class` `CodeModeResult` - `crates/anvil-codemode/src/lib.rs:64`
- `function` `execute_script` - `crates/anvil-codemode/src/lib.rs:112`
- `function` `execute_in_process` - `crates/anvil-codemode/src/lib.rs:130`
- `function` `cap_own_memory` - `crates/anvil-codemode/src/limits.rs:9`
- `function` `cap_own_memory` - `crates/anvil-codemode/src/limits.rs:23`
- `constant` `WORKER_ARG` - `crates/anvil-codemode/src/worker.rs:25`
- `function` `use_worker_process` - `crates/anvil-codemode/src/worker.rs:38`
- `function` `worker_program` - `crates/anvil-codemode/src/worker.rs:43`
- `function` `worker_main` - `crates/anvil-codemode/src/worker.rs:64`
- `function` `execute_in_worker` - `crates/anvil-codemode/src/worker.rs:121`
<!-- anvil:outline:end -->

# Invariants

- The host kills the worker at the script's deadline plus a short grace, so a single native call
  Boa cannot interrupt (a huge `Array.from`) stops there; in-process, only the caller returns.
- On Unix the worker caps its address space at `max_memory_mb` (`RLIMIT_AS`, default 1024 MiB):
  an allocation past it aborts the worker alone and the host reports "ran out of memory".
  Windows has no cap (a Job Object needs `unsafe` FFI, which the workspace forbids), so there
  the timeout is the bound; macOS does not enforce `RLIMIT_AS`.
- Tool calls always run in the host process, so allowlist and call limits hold in both modes.

# Dependencies

`boa_engine` for the VM; `rustix` (Unix) for the worker's `setrlimit`. The host binary must call
`worker_main` when its first argument is `WORKER_ARG`.

# Related

- [proxy](../../anvil-mcp/proxy/overview.md)
