---
type: Code Module
title: transport
description: "Buffered stdio JSON-RPC 2.0: reads newline-delimited or Content-Length frames with a size limit and answers a broken one without ending the server."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:49.749Z"
sources:
  - id: transport.rs
    resource: "../../../../crates/anvil-mcp/src/transport.rs"
    title: crates/anvil-mcp/src/transport.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-mcp/src/transport.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 61bac65ac6c504f6
---

# Purpose

The MCP server lives as long as the session. One bad frame must cost its sender an error, not cost the agent every Anvil tool until it restarts.

# Responsibilities

- Reads requests and notifications, newline-delimited or with a `Content-Length` header, and writes responses in the framing the client used.
- `JsonRpcRequest`, `JsonRpcResponse`, `JsonRpcError` and the standard error codes.
- Not responsible for what a method does: [protocol](../protocol/overview.md) routes it.

# Public interface

<!-- anvil:outline:start -->
- `constant` `JSONRPC_VERSION` - `crates/anvil-mcp/src/transport.rs:10`
- `constant` `PARSE_ERROR` - `crates/anvil-mcp/src/transport.rs:11`
- `constant` `INVALID_REQUEST` - `crates/anvil-mcp/src/transport.rs:12`
- `constant` `METHOD_NOT_FOUND` - `crates/anvil-mcp/src/transport.rs:13`
- `constant` `INVALID_PARAMS` - `crates/anvil-mcp/src/transport.rs:14`
- `constant` `INTERNAL_ERROR` - `crates/anvil-mcp/src/transport.rs:15`
- `constant` `MAX_MCP_FRAME_BYTES` - `crates/anvil-mcp/src/transport.rs:18`
- `class` `JsonRpcRequest` - `crates/anvil-mcp/src/transport.rs:33`
- `class` `JsonRpcResponse` - `crates/anvil-mcp/src/transport.rs:44`
- `class` `JsonRpcError` - `crates/anvil-mcp/src/transport.rs:55`
- `method` `ok` - `crates/anvil-mcp/src/transport.rs:64`
- `method` `err` - `crates/anvil-mcp/src/transport.rs:69`
- `function` `run_stdio_loop` - `crates/anvil-mcp/src/transport.rs:80`
- `function` `serve_reader_writer` - `crates/anvil-mcp/src/transport.rs:92`
<!-- anvil:outline:end -->

# Invariants

- A frame over `MAX_MCP_FRAME_BYTES` (16 MiB) is drained and answered with an error.
- A line that is not UTF-8, or not JSON, is answered with `PARSE_ERROR` and the next one is read. The answer carries the request's id when it can still be read, so the client does not wait for it.
- Only the end of the input ends the loop.

# Dependencies

`serde_json`.

# Related

- [protocol](../protocol/overview.md)
