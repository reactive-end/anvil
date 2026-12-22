---
type: Code Module
title: protocol
description: "MCP lifecycle for both protocol eras (legacy initialize and stateless 2026-07-28), tool dispatch, and the tasks extension that runs check in the background."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:14.940Z"
sources:
  - id: protocol.rs
    resource: "../../../../crates/anvil-mcp/src/protocol.rs"
    title: crates/anvil-mcp/src/protocol.rs
    last_modified: "2026-12-12T18:37:50-04:00"
  - id: router.rs
    resource: "../../../../crates/anvil-mcp/src/router.rs"
    title: crates/anvil-mcp/src/router.rs
    last_modified: "2026-12-12T18:37:50-04:00"
  - id: tasks.rs
    resource: "../../../../crates/anvil-mcp/src/tasks.rs"
    title: crates/anvil-mcp/src/tasks.rs
    last_modified: "2026-12-12T18:37:50-04:00"
  - id: tools_check.rs
    resource: "../../../../crates/anvil-mcp/src/tools_check.rs"
    title: crates/anvil-mcp/src/tools_check.rs
    last_modified: "2026-12-12T18:37:50-04:00"
  - id: skills.rs
    resource: "../../../../crates/anvil-mcp/src/skills.rs"
    title: crates/anvil-mcp/src/skills.rs
x-anvil-paths:
  - crates/anvil-mcp/src/protocol.rs
  - crates/anvil-mcp/src/router.rs
  - crates/anvil-mcp/src/skills.rs
  - crates/anvil-mcp/src/tasks.rs
  - crates/anvil-mcp/src/tools_check.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 85c566965e6be5ed
---

# Purpose

Clients now speak two eras of MCP: the `initialize` handshake (2024-11-05 to 2025-11-25) and the stateless 2026-07-28 revision, where every request names its version and capabilities. The server answers each request in the era it opens with, and a client that supports the tasks extension can run `anvil check` in the background instead of waiting for it.

# Responsibilities

- `protocol.rs`: reads a request's era from `params._meta` (`io.modelcontextprotocol/protocolVersion`, `clientCapabilities`), rejects an unknown version with `-32022` and the supported list, and a modern request without capabilities with `-32602`; builds `server/discover`, adds `resultType` and `serverInfo` to modern results and `ttlMs`/`cacheScope` to `tools/list`; `initialize` negotiates a known legacy version (the newest when the asked one is unknown).
- `router.rs`: the method switch (`initialize`, `server/discover`, `ping`, `tools/list`, `tools/call`, `tasks/get|update|cancel`) and the dispatch of each tool to its handler.
- `tasks.rs`: a task is a child `anvil` process writing to `.harness/.state/mcp-tasks/<id>.log`; `tasks/get` polls it and returns the tool's result once it exits, `tasks/cancel` kills it; finished tasks live an hour and the newest 20 logs are kept.
- `skills.rs`: Anvil's embedded skills through the MCP skills extension (`skills/list`, `skills/get`) and
  as resources (`skill://anvil/<name>/SKILL.md`), with the SHA-256 digest of each file.
- `tools_check.rs`: the `check` tool (`tier`, `scope`, `no_tests`, `staged`) and its result, the output shortened when long and `structuredContent.passed`.
- Not responsible for the other tools' behaviour: each lives in its own `tools_*` module.

# Public interface

<!-- anvil:outline:start -->
- `constant` `MODERN_VERSION` - `crates/anvil-mcp/src/protocol.rs:11`
- `constant` `LEGACY_VERSIONS` - `crates/anvil-mcp/src/protocol.rs:13`
- `constant` `UNSUPPORTED_PROTOCOL_VERSION` - `crates/anvil-mcp/src/protocol.rs:15`
- `constant` `TASKS_EXTENSION` - `crates/anvil-mcp/src/protocol.rs:17`
- `constant` `LIST_TTL_MS` - `crates/anvil-mcp/src/protocol.rs:19`
- `class` `Era` - `crates/anvil-mcp/src/protocol.rs:27`
- `method` `is_modern` - `crates/anvil-mcp/src/protocol.rs:35`
- `function` `supported_versions` - `crates/anvil-mcp/src/protocol.rs:41`
- `function` `request_era` - `crates/anvil-mcp/src/protocol.rs:47`
- `function` `negotiate_legacy` - `crates/anvil-mcp/src/protocol.rs:88`
- `function` `server_info` - `crates/anvil-mcp/src/protocol.rs:95`
- `function` `capabilities` - `crates/anvil-mcp/src/protocol.rs:100`
- `function` `discover_result` - `crates/anvil-mcp/src/protocol.rs:109`
- `function` `discover_result_for` - `crates/anvil-mcp/src/protocol.rs:116`
- `function` `finish_result` - `crates/anvil-mcp/src/protocol.rs:129`
- `function` `tools_list_result` - `crates/anvil-mcp/src/protocol.rs:143`
- `constant` `SERVER_INSTRUCTIONS` - `crates/anvil-mcp/src/router.rs:20`
- `function` `dispatch` - `crates/anvil-mcp/src/router.rs:23`
- `typealias` `Finish` - `crates/anvil-mcp/src/tasks.rs:22`
- `class` `Job` - `crates/anvil-mcp/src/tasks.rs:25`
- `class` `TaskRegistry` - `crates/anvil-mcp/src/tasks.rs:63`
- `method` `start` - `crates/anvil-mcp/src/tasks.rs:69`
- `method` `get` - `crates/anvil-mcp/src/tasks.rs:104`
- `method` `cancel` - `crates/anvil-mcp/src/tasks.rs:118`
- `function` `run_now` - `crates/anvil-mcp/src/tasks.rs:150`
- `function` `check_job` - `crates/anvil-mcp/src/tools_check.rs:16`
<!-- anvil:outline:end -->

# Invariants

- A legacy client sees exactly what it saw before: no `resultType`, no cache hints, no tasks.
- A task is only created for a request that declared the tasks extension; without it `check` runs to the end inside the call.
- A skill already synced to the repository is left out of the lists, so an agent that reads it from disk
  does not see it twice; its URI still answers.
- Tasks die with the server process (their children are killed on drop), so a closed session leaves no `anvil check` running.

# Dependencies

Uses `anvil-core`'s `compressor::shorten` for long output and the `anvil` binary the server runs from (or `anvil` on `PATH` when it is not running as Anvil) for tasks.

# Related

- [proxy](../proxy/overview.md), the umbrella gateway, answers both eras the same way.
- [search_cascade](../search_cascade/overview.md).
