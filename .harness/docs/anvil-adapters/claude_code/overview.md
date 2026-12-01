---
type: Code Module
title: claude_code
description: "Claude Code adapter: hook JSON translation, non-destructive `.claude/settings.json` and `.mcp.json` merging, the orchestrator/executor agent files, and the embedded `anvil-mode` mod."
status: draft
generated:
  by: anvil/0.12.2
  at: "2026-12-01T22:13:33.152Z"
sources:
  - id: claude_code
    resource: "../../../../crates/anvil-adapters/src/claude_code/"
    title: crates/anvil-adapters/src/claude_code/**
    last_modified: "2026-12-01T16:51:17-04:00"
  - id: claude_code.rs
    resource: "../../../../crates/anvil-adapters/src/claude_code.rs"
    title: crates/anvil-adapters/src/claude_code.rs
    last_modified: "2026-12-01T16:51:17-04:00"
x-anvil-paths:
  - crates/anvil-adapters/src/claude_code/**
  - crates/anvil-adapters/src/claude_code.rs
x-anvil-synced-commit: 5f28a7628126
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
- `module` `permissions` - `crates/anvil-adapters/src/claude_code.rs:6`
- `module` `plugin` - `crates/anvil-adapters/src/claude_code.rs:7`
- `function` `parse_input` - `crates/anvil-adapters/src/claude_code.rs:47`
- `function` `render_output` - `crates/anvil-adapters/src/claude_code.rs:116`
- `constant` `ORCHESTRATOR_AGENT` - `crates/anvil-adapters/src/claude_code/agents.rs:18`
- `constant` `EXECUTOR_AGENT` - `crates/anvil-adapters/src/claude_code/agents.rs:21`
- `function` `sync_agents` - `crates/anvil-adapters/src/claude_code/agents.rs:28`
- `function` `local_settings_path` - `crates/anvil-adapters/src/claude_code/agents.rs:50`
- `function` `is_default_agent` - `crates/anvil-adapters/src/claude_code/agents.rs:55`
- `function` `set_default_agent` - `crates/anvil-adapters/src/claude_code/agents.rs:64`
- `function` `settings_config_path` - `crates/anvil-adapters/src/claude_code/config.rs:27`
- `function` `mcp_config_path` - `crates/anvil-adapters/src/claude_code/config.rs:32`
- `function` `merge_settings_config` - `crates/anvil-adapters/src/claude_code/config.rs:116`
- `function` `merge_settings_with_guard` - `crates/anvil-adapters/src/claude_code/config.rs:122`
- `function` `merge_mcp_config` - `crates/anvil-adapters/src/claude_code/config.rs:149`
- `function` `merge_umbrella_mcp_config` - `crates/anvil-adapters/src/claude_code/config.rs:154`
- `function` `guard_permission_rules` - `crates/anvil-adapters/src/claude_code/config.rs:190`
- `class` `McpServer` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:13`
- `method` `tool_pattern` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:22`
- `function` `tool_pattern` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:28`
- `class` `ClaudeHome` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:34`
- `method` `locate` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:43`
- `function` `discover` - `crates/anvil-adapters/src/claude_code/mcp_servers.rs:56`
- `class` `Decision` - `crates/anvil-adapters/src/claude_code/permissions.rs:12`
- `class` `BashRules` - `crates/anvil-adapters/src/claude_code/permissions.rs:22`
- `method` `load` - `crates/anvil-adapters/src/claude_code/permissions.rs:31`
- `method` `from_patterns` - `crates/anvil-adapters/src/claude_code/permissions.rs:67`
- `method` `decide` - `crates/anvil-adapters/src/claude_code/permissions.rs:73`
- `constant` `MARKETPLACE` - `crates/anvil-adapters/src/claude_code/plugin.rs:12`
- `constant` `PLUGIN_ID` - `crates/anvil-adapters/src/claude_code/plugin.rs:14`
- `constant` `FILES` - `crates/anvil-adapters/src/claude_code/plugin.rs:26`
- `function` `embedded_version` - `crates/anvil-adapters/src/claude_code/plugin.rs:47`
- `function` `write_marketplace` - `crates/anvil-adapters/src/claude_code/plugin.rs:64`
- `function` `remove_marketplace` - `crates/anvil-adapters/src/claude_code/plugin.rs:99`
<!-- anvil:outline:end -->

# Invariants

- User-owned settings and servers survive every sync; only Anvil's entries change.
- Claude Code's shell tools report no exit code: `PostToolUse` means the call succeeded (exit 0) and `PostToolUseFailure`, registered and handled like `PostToolUse`, that it failed (exit 1); an interrupted command gets none. The circuit breaker and the resume brief read that code.
- Wrapping a command with `anvil run --` never changes Claude Code's permission outcome: `permissions` reads the `Bash(...)` rules of the user's and the project's settings (deny > ask > allow; `prefix:*`, `*`, exact) and the wrap happens only when both commands get the same decision and the original is neither ask nor deny.
- `UserPromptSubmit` drains the inbox before its own messages, so the advisories the last `Stop` queued for the agent (docs to refresh, visual QA) reach it with the next prompt.

# Dependencies

`anvil-core` (config), the templates and contract of `anvil-adapters`, and [antigravity](../antigravity/overview.md) for the shared pieces.

# Related

- [sync](../sync/overview.md)
- [managed_mcp](../managed_mcp/overview.md)
- [integrations](../../anvil/integrations/overview.md)
