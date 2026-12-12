---
type: Code Module
title: proxy
description: "Code Mode proxy gateway: wraps external stdio MCP servers behind `proxy_search` and `proxy_exec`, so agents reach many tools without loading every schema."
status: draft
generated:
  by: anvil/0.13.2
  at: "2026-12-12T23:06:02.566Z"
sources:
  - id: proxy
    resource: "../../../../crates/anvil-mcp/src/proxy/"
    title: crates/anvil-mcp/src/proxy/**
    last_modified: "2026-11-29T11:18:41-04:00"
  - id: proxy.rs
    resource: "../../../../crates/anvil-mcp/src/proxy.rs"
    title: crates/anvil-mcp/src/proxy.rs
    last_modified: "2026-12-12T18:37:50-04:00"
x-anvil-paths:
  - crates/anvil-mcp/src/proxy/**
  - crates/anvil-mcp/src/proxy.rs
x-anvil-synced-commit: 19f42e6553a9
---

# Purpose

Each MCP server adds tool schemas to the agent's context; the proxy exposes two tools instead and lets Code Mode scripts call the upstream tools by name.

# Responsibilities

- `proxy.rs`: the gateway and its two tools.
- `upstream`: spawns the upstream servers, sends JSON-RPC requests with a timeout, and shuts them down.
- `classify`: decides whether an upstream tool mutates anything.
- Answers both protocol eras like the Anvil server: `initialize` with a negotiated legacy version, `server/discover` and `_meta`-versioned requests with `resultType`, `serverInfo` and cache hints on `tools/list` (see [protocol](../protocol/overview.md)); it offers no tasks.

# Public interface

<!-- anvil:outline:start -->
- `class` `ProxyConfig` - `crates/anvil-mcp/src/proxy.rs:34`
- `class` `ProxyServerSpec` - `crates/anvil-mcp/src/proxy.rs:41`
- `class` `ProxyGateway` - `crates/anvil-mcp/src/proxy.rs:61`
- `method` `new` - `crates/anvil-mcp/src/proxy.rs:71`
- `method` `run_stdio` - `crates/anvil-mcp/src/proxy.rs:91`
- `method` `handle_message` - `crates/anvil-mcp/src/proxy.rs:96`
- `function` `format_ts_signature` - `crates/anvil-mcp/src/proxy.rs:399`
- `function` `redact_json_secrets` - `crates/anvil-mcp/src/proxy.rs:418`
- `constant` `STRICT_MUTATING_TOKENS` - `crates/anvil-mcp/src/proxy/classify.rs:7`
- `constant` `MUTATION_TOKENS` - `crates/anvil-mcp/src/proxy/classify.rs:54`
- `constant` `PURE_READ_VERBS` - `crates/anvil-mcp/src/proxy/classify.rs:60`
- `constant` `NOUN_READ_PREFIXES` - `crates/anvil-mcp/src/proxy/classify.rs:86`
- `constant` `UNAMBIGUOUS_TAIL_MUTATIONS` - `crates/anvil-mcp/src/proxy/classify.rs:91`
- `class` `ToolHints` - `crates/anvil-mcp/src/proxy/classify.rs:99`
- `method` `from_tool` - `crates/anvil-mcp/src/proxy/classify.rs:106`
- `function` `is_mutating_tool` - `crates/anvil-mcp/src/proxy/classify.rs:118`
- `function` `is_mutating_tool_name` - `crates/anvil-mcp/src/proxy/classify.rs:130`
- `function` `tokenize_tool_name` - `crates/anvil-mcp/src/proxy/classify.rs:161`
- `class` `UpstreamClient` - `crates/anvil-mcp/src/proxy/upstream.rs:5`
- `method` `spawn` - `crates/anvil-mcp/src/proxy/upstream.rs:20`
- `method` `notify` - `crates/anvil-mcp/src/proxy/upstream.rs:54`
- `method` `request` - `crates/anvil-mcp/src/proxy/upstream.rs:65`
- `function` `spawn_stdout_reader` - `crates/anvil-mcp/src/proxy/upstream.rs:106`
- `function` `proxy_request_timeout` - `crates/anvil-mcp/src/proxy/upstream.rs:135`
<!-- anvil:outline:end -->

# Invariants

- Classification fails closed: only a tool whose name reads as a query (`get_*`, `list_*`, `search_*`) with no action word counts as read-only, and a server's `readOnlyHint` can confirm but never clear a name that says it acts.

# Dependencies

`anvil-codemode` (the sandbox), `anvil-memory`, `anvil-core`, and the MCP transport.

# Related

- [anvil-codemode](../../anvil-codemode/anvil-codemode/overview.md)
- [search_cascade](../search_cascade/overview.md)
