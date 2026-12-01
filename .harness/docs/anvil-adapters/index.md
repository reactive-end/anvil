---
okf_version: "0.3"
---

# Subdirectories

* [antigravity](antigravity/index.md) - Antigravity adapter: translates its hook JSON to Anvil's contract and generates `.agents/hooks.json` and `.agents/mcp_config.json` without overwriting user entries.
* [claude_code](claude_code/index.md) - Claude Code adapter: hook JSON translation, non-destructive `.claude/settings.json` and `.mcp.json` merging, the orchestrator/executor agent files, and the embedded `anvil-mode` mod.
* [managed_mcp](managed_mcp/index.md) - MCP servers Anvil registers on request (Chrome DevTools, the database Toolbox) in every adapter's config, plus an executor grant, removed again when switched off.
* [sync](sync/index.md) - Non-destructive `anvil init` and `anvil sync`: managed blocks in agent docs, built-in skills, `.gitignore` entries, umbrella workspaces, and drift detection.
