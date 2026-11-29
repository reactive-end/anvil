---
type: Code Module
title: claude_code
description: "5 source files, 31 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:04.574Z"
x-anvil-paths:
  - crates/anvil-adapters/src/claude_code/**
  - crates/anvil-adapters/src/claude_code.rs
x-anvil-synced-commit: db88ea78dc1b
---
# claude_code

## Purpose

5 source files, 31 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `agents` - `crates/anvil-adapters/src/claude_code.rs:3`
- `module` `config` - `crates/anvil-adapters/src/claude_code.rs:4`
- `module` `mcp_servers` - `crates/anvil-adapters/src/claude_code.rs:5`
- `module` `plugin` - `crates/anvil-adapters/src/claude_code.rs:6`
- `function` `parse_input` - `crates/anvil-adapters/src/claude_code.rs:44`
- `function` `render_output` - `crates/anvil-adapters/src/claude_code.rs:82`
- `constant` `ORCHESTRATOR_AGENT` - `crates/anvil-adapters/src/claude_code/agents.rs:18`
- `constant` `EXECUTOR_AGENT` - `crates/anvil-adapters/src/claude_code/agents.rs:21`
- `function` `sync_agents` - `crates/anvil-adapters/src/claude_code/agents.rs:28`
- `function` `local_settings_path` - `crates/anvil-adapters/src/claude_code/agents.rs:50`
- `function` `is_default_agent` - `crates/anvil-adapters/src/claude_code/agents.rs:55`
- `function` `set_default_agent` - `crates/anvil-adapters/src/claude_code/agents.rs:64`
- `function` `settings_config_path` - `crates/anvil-adapters/src/claude_code/config.rs:26`
- `function` `mcp_config_path` - `crates/anvil-adapters/src/claude_code/config.rs:31`
- `function` `merge_settings_config` - `crates/anvil-adapters/src/claude_code/config.rs:115`
- `function` `merge_settings_with_guard` - `crates/anvil-adapters/src/claude_code/config.rs:121`
- `function` `merge_mcp_config` - `crates/anvil-adapters/src/claude_code/config.rs:145`
- `function` `merge_umbrella_mcp_config` - `crates/anvil-adapters/src/claude_code/config.rs:150`
- `function` `guard_permission_rules` - `crates/anvil-adapters/src/claude_code/config.rs:186`
- `class` `McpServer` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:13`
- `method` `tool_pattern` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:22`
- `function` `tool_pattern` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:28`
- `class` `ClaudeHome` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:34`
- `method` `locate` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:43`
- `function` `discover` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:56`
- `constant` `MARKETPLACE` - `crates/anvil-adapters/src/claude_code/plugin.rs:12`
- `constant` `PLUGIN_ID` - `crates/anvil-adapters/src/claude_code/plugin.rs:14`
- `constant` `FILES` - `crates/anvil-adapters/src/claude_code/plugin.rs:26`
- `function` `embedded_version` - `crates/anvil-adapters/src/claude_code/plugin.rs:47`
- `function` `write_marketplace` - `crates/anvil-adapters/src/claude_code/plugin.rs:64`
- `function` `remove_marketplace` - `crates/anvil-adapters/src/claude_code/plugin.rs:99`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
