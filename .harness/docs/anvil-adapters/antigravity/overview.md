---
type: Code Module
title: antigravity
description: "Antigravity adapter: translates its hook JSON to Anvil's contract and generates `.agents/hooks.json` and `.agents/mcp_config.json` without overwriting user entries."
status: draft
generated:
  by: anvil/0.12.1
  at: "2026-12-01T20:50:48.906Z"
sources:
  - id: antigravity
    resource: "../../../../crates/anvil-adapters/src/antigravity/"
    title: crates/anvil-adapters/src/antigravity/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: antigravity.rs
    resource: "../../../../crates/anvil-adapters/src/antigravity.rs"
    title: crates/anvil-adapters/src/antigravity.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-adapters/src/antigravity/**
  - crates/anvil-adapters/src/antigravity.rs
x-anvil-synced-commit: eb202c2f4df0
x-anvil-synced-digest: 45804f58a376a6dd
---

# Purpose

Antigravity calls hooks with its own JSON shapes and reads its own config files; this module is the thin layer that lets the same Anvil hooks and MCP server work there.

# Responsibilities

- Hook translation between Antigravity's JSON and the shared hook contract (`crate::contract`).
- `config`: non-destructive generation and merging of `.agents/hooks.json` and `.agents/mcp_config.json`.
- Not responsible for what a hook decides: `anvil-hooks` does.

# Public interface

<!-- anvil:outline:start -->
- `module` `config` - `crates/anvil-adapters/src/antigravity.rs:3`
- `function` `parse_input` - `crates/anvil-adapters/src/antigravity.rs:47`
- `function` `render_output` - `crates/anvil-adapters/src/antigravity.rs:97`
- `function` `hooks_config_path` - `crates/anvil-adapters/src/antigravity/config.rs:21`
- `function` `mcp_config_path` - `crates/anvil-adapters/src/antigravity/config.rs:26`
- `function` `merge_hooks_config` - `crates/anvil-adapters/src/antigravity/config.rs:31`
- `function` `merge_mcp_config` - `crates/anvil-adapters/src/antigravity/config.rs:49`
- `function` `merge_umbrella_mcp_config` - `crates/anvil-adapters/src/antigravity/config.rs:54`
- `function` `merge_mcp_servers_json` - `crates/anvil-adapters/src/antigravity/config.rs:58`
- `function` `merge_umbrella_mcp_servers_json` - `crates/anvil-adapters/src/antigravity/config.rs:75`
- `function` `read_json_object` - `crates/anvil-adapters/src/antigravity/config.rs:110`
- `function` `ensure_object_field` - `crates/anvil-adapters/src/antigravity/config.rs:127`
- `function` `ensure_array_field` - `crates/anvil-adapters/src/antigravity/config.rs:139`
<!-- anvil:outline:end -->

# Invariants

- Merging is non-destructive: entries the user added stay; only Anvil's own entries are written or updated.
- Antigravity never sends `PostToolUseFailure`; the event renders like `PostToolUse` here so both adapters share one contract.

# Dependencies

The shared hook contract and inbox of `anvil-adapters`, and [sync](../sync/overview.md), which calls the generators.

# Related

- [sync](../sync/overview.md)
- [claude_code](../claude_code/overview.md)
