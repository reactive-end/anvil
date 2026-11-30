---
type: Code Module
title: anvil-codemode
description: "1 source files, 5 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:38:56.070Z"
x-anvil-paths:
  - crates/anvil-codemode/src/**
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: 767352b97da2da95
---
# anvil-codemode

## Purpose

1 source files, 5 exported symbols.

## Responsibilities

Runs agent-written JavaScript (MCP `code_exec`, the proxy) in a Boa sandbox with no file system
or network: only the allowlisted tools, reached through the host's `ToolDispatcher`, under call,
loop, recursion, timeout, memory and output budgets. It does not decide which tools are safe;
callers pass the allowlist.

When the host binary registers itself with `use_worker_process` (the `anvil` binary does at
start-up), each script runs in a child process (`anvil __codemode-worker`) that talks line JSON
to the host: one request, a `call` line per tool call, a final `done` line. Otherwise the script
runs on a thread of the caller's process (library tests, embedders).

## Public interface

<!-- anvil:outline:start -->
- `interface` `ToolDispatcher` - `crates/anvil-codemode/src/lib.rs:20`
- `method` `call` - `crates/anvil-codemode/src/lib.rs:21`
- `class` `CodeModePolicy` - `crates/anvil-codemode/src/lib.rs:26`
- `class` `CodeModeResult` - `crates/anvil-codemode/src/lib.rs:48`
- `function` `execute_script` - `crates/anvil-codemode/src/lib.rs:95`
- `function` `cap_own_memory` - `crates/anvil-codemode/src/limits.rs:9`
- `function` `cap_own_memory` - `crates/anvil-codemode/src/limits.rs:23`
- `constant` `WORKER_ARG` - `crates/anvil-codemode/src/worker.rs:25`
- `function` `use_worker_process` - `crates/anvil-codemode/src/worker.rs:38`
- `function` `worker_program` - `crates/anvil-codemode/src/worker.rs:43`
- `function` `worker_main` - `crates/anvil-codemode/src/worker.rs:64`
- `function` `execute_in_worker` - `crates/anvil-codemode/src/worker.rs:121`
<!-- anvil:outline:end -->

## Invariants

- The host kills the worker at the script's deadline plus a short grace, so a single native call
  Boa cannot interrupt (a huge `Array.from`) stops there; in-process, only the caller returns.
- On Unix the worker caps its address space at `max_memory_mb` (`RLIMIT_AS`, default 1024 MiB):
  an allocation past it aborts the worker alone and the host reports "ran out of memory".
  Windows has no cap (a Job Object needs `unsafe` FFI, which the workspace forbids), so there
  the timeout is the bound; macOS does not enforce `RLIMIT_AS`.
- Tool calls always run in the host process, so allowlist and call limits hold in both modes.

## Dependencies

`boa_engine` for the VM; `rustix` (Unix) for the worker's `setrlimit`. The host binary must call
`worker_main` when its first argument is `WORKER_ARG`.

## Related

_Neighbouring modules and concepts, as links._
