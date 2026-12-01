---
type: Code Module
title: claude_code
description: "Claude Code adapter: hook JSON translation, non-destructive `.claude/settings.json` and `.mcp.json` merging, the orchestrator/executor agent files, and the embedded `anvil-mode` mod."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:13.997Z"
sources:
  - id: claude_code
    resource: "../../../../crates/anvil-adapters/src/claude_code/"
    title: crates/anvil-adapters/src/claude_code/**
    last_modified: "2026-11-28T23:54:16-04:00"
  - id: claude_code.rs
    resource: "../../../../crates/anvil-adapters/src/claude_code.rs"
    title: crates/anvil-adapters/src/claude_code.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-adapters/src/claude_code/**
  - crates/anvil-adapters/src/claude_code.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Claude Code is Anvil's main host; this module writes everything it needs to run Anvil's hooks, MCP server, agents, and mod, and translates its hook payloads to the shared contract.

# Responsibilities

- Hook payload translation for Claude Code.
- `config`: merges `.claude/settings.json` and `.mcp.json` without dropping the user's entries.
- `agents`: the orchestrator and executor agent definitions, one file each because a model picker row holds a single model and effort.
- `plugin`: the `anvil-mode` mod embedded in the binary and the Anvil-owned folder it is served from.
- `mcp_servers`: the MCP servers Claude Code would start in a repository, read from its config files (servers the desktop app adds itself are accepted by name).

# Public interface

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

# Invariants

- User-owned settings and servers survive every sync; only Anvil's entries change.

# Dependencies

`anvil-core` (config), the templates and contract of `anvil-adapters`, and [antigravity](../antigravity/overview.md) for the shared pieces.

# Related

- [sync](../sync/overview.md)
- [managed_mcp](../managed_mcp/overview.md)
- [integrations](../../anvil/integrations/overview.md)
