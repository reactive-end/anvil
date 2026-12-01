---
type: Code Module
title: managed_mcp
description: "MCP servers Anvil registers on request (Chrome DevTools, the database Toolbox) in every adapter's config, plus an executor grant, removed again when switched off."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:14.297Z"
sources:
  - id: managed_mcp
    resource: "../../../../crates/anvil-adapters/src/managed_mcp/"
    title: crates/anvil-adapters/src/managed_mcp/**
    last_modified: "2026-11-27T19:44:50-04:00"
  - id: managed_mcp.rs
    resource: "../../../../crates/anvil-adapters/src/managed_mcp.rs"
    title: crates/anvil-adapters/src/managed_mcp.rs
    last_modified: "2026-11-27T19:44:50-04:00"
x-anvil-paths:
  - crates/anvil-adapters/src/managed_mcp/**
  - crates/anvil-adapters/src/managed_mcp.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Some tools are only useful to agents as MCP servers; Anvil adds them for every agent host at once so a user enables a server with one command instead of editing several config files.

# Responsibilities

- Writes one entry per managed server in each adapter's MCP config (Claude Code, Antigravity, Codex) and grants it to executors.
- `codex_toml`: the server's section in `.codex/config.toml`.
- Removes the entries when the server is switched off.

# Public interface

<!-- anvil:outline:start -->
- `class` `ManagedServer` - `crates/anvil-adapters/src/managed_mcp.rs:22`
- `method` `entry` - `crates/anvil-adapters/src/managed_mcp.rs:34`
- `method` `is_managed_entry` - `crates/anvil-adapters/src/managed_mcp.rs:38`
- `method` `executor_tool` - `crates/anvil-adapters/src/managed_mcp.rs:46`
- `function` `merge_json_servers` - `crates/anvil-adapters/src/managed_mcp.rs:53`
- `function` `set_executor_tool` - `crates/anvil-adapters/src/managed_mcp.rs:78`
- `function` `apply` - `crates/anvil-adapters/src/managed_mcp.rs:96`
- `function` `merge_codex_server` - `crates/anvil-adapters/src/managed_mcp/codex_toml.rs:17`
- `function` `codex_server_present` - `crates/anvil-adapters/src/managed_mcp/codex_toml.rs:44`
<!-- anvil:outline:end -->

# Invariants

- Only the entry Anvil wrote is ever touched: a server of the same name that the user configured with other options stays as it is.

# Dependencies

`anvil-core` config and the adapters' config writers ([claude_code](../claude_code/overview.md), [antigravity](../antigravity/overview.md)).

# Related

- [claude_code](../claude_code/overview.md)
- [antigravity](../antigravity/overview.md)
