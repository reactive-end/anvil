---
type: Code Module
title: proxy
description: "3 source files, 24 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:14.033Z"
x-anvil-paths:
  - crates/anvil-mcp/src/proxy/**
  - crates/anvil-mcp/src/proxy.rs
x-anvil-synced-commit: db88ea78dc1b
---
# proxy

## Purpose

3 source files, 24 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `ProxyConfig` - `crates/anvil-mcp/src/proxy.rs:33`
- `class` `ProxyServerSpec` - `crates/anvil-mcp/src/proxy.rs:40`
- `class` `ProxyGateway` - `crates/anvil-mcp/src/proxy.rs:60`
- `method` `new` - `crates/anvil-mcp/src/proxy.rs:70`
- `method` `run_stdio` - `crates/anvil-mcp/src/proxy.rs:90`
- `method` `handle_message` - `crates/anvil-mcp/src/proxy.rs:95`
- `function` `format_ts_signature` - `crates/anvil-mcp/src/proxy.rs:375`
- `function` `redact_json_secrets` - `crates/anvil-mcp/src/proxy.rs:394`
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

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
