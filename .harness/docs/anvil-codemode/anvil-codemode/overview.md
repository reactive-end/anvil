---
type: Code Module
title: anvil-codemode
description: "Boa-based JavaScript sandbox for Code Mode: agent scripts call allowlisted tools under call, loop, recursion, time, memory, and output budgets, in a killable worker process."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T23:11:06.969Z"
sources:
  - id: src
    resource: "../../../../crates/anvil-codemode/src/"
    title: crates/anvil-codemode/src/**
    last_modified: "2026-11-30T02:19:15-04:00"
x-anvil-paths:
  - crates/anvil-codemode/src/**
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: f7183a3b3084e497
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
- `function` `died_of_memory` - `crates/anvil-codemode/src/limits.rs:15`
- `function` `cap_own_memory` - `crates/anvil-codemode/src/limits.rs:25`
- `function` `cap_own_memory` - `crates/anvil-codemode/src/limits.rs:39`
- `constant` `WORKER_ARG` - `crates/anvil-codemode/src/worker.rs:25`
- `function` `use_worker_process` - `crates/anvil-codemode/src/worker.rs:38`
- `function` `worker_program` - `crates/anvil-codemode/src/worker.rs:43`
- `function` `worker_main` - `crates/anvil-codemode/src/worker.rs:64`
- `function` `execute_in_worker` - `crates/anvil-codemode/src/worker.rs:121`
<!-- anvil:outline:end -->

# Invariants

- The host kills the worker at the script's deadline plus a short grace, so a single native call
  Boa cannot interrupt (a huge `Array.from`) stops there; in-process, only the caller returns.
- The worker caps its own memory at `max_memory_mb` (default 1024 MiB), and one past the cap dies
  alone with "ran out of memory". On Linux the cap is `RLIMIT_AS`, so the allocation itself fails.
  Windows would need a Job Object (`unsafe` FFI, which the workspace forbids) and macOS does not
  enforce `RLIMIT_AS`; there a watchdog thread reads the process's memory every 20 ms (commit charge
  on Windows, resident memory on macOS) and ends the worker. A script can go a little past the cap
  between two readings.
- Tool calls always run in the host process, so allowlist and call limits hold in both modes.

# Dependencies

`boa_engine` for the VM; `rustix` (Linux) for the worker's `setrlimit`, `sysinfo` elsewhere for
its watchdog. The host binary must call
`worker_main` when its first argument is `WORKER_ARG`.

# Related

- [proxy](../../anvil-mcp/proxy/overview.md)
