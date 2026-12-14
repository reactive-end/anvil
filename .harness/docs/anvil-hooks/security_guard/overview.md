---
type: Code Module
title: security_guard
description: "PreToolUse security guard: asks before destructive shell commands, protects secret files and generated Godot metadata, and keeps its own configuration out of the agent's reach."
status: draft
generated:
  by: anvil/0.14.0
  at: "2026-12-14T14:23:22.185Z"
sources:
  - id: security_guard
    resource: "../../../../crates/anvil-hooks/src/security_guard/"
    title: crates/anvil-hooks/src/security_guard/**
    last_modified: "2026-12-14T10:23:04-04:00"
  - id: security_guard.rs
    resource: "../../../../crates/anvil-hooks/src/security_guard.rs"
    title: crates/anvil-hooks/src/security_guard.rs
    last_modified: "2026-12-14T10:23:04-04:00"
  - id: db_reads.rs
    resource: "../../../../crates/anvil-hooks/src/db_reads.rs"
    title: crates/anvil-hooks/src/db_reads.rs
    last_modified: "2026-12-14T10:23:04-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/security_guard/**
  - crates/anvil-hooks/src/security_guard.rs
  - crates/anvil-hooks/src/db_reads.rs
x-anvil-synced-commit: e2b983e23bb3
---

# Purpose

Agents run shell commands quickly and sometimes destructively; the guard stops the accidents (a forced push, deleting tracked work, reading a credentials file) before they happen.

# Responsibilities

- `security_guard.rs`: the decision for shell commands and file tools.
- `inputs`: the text the guard inspects beyond a plain command, and its self-protection rules.
- `probes`: 23 attack probes (wrapper shells, `eval`, `find -delete`, `xargs`, Python, Node and Perl one-liners, base64 payloads, piped installers, PowerShell, secret files, Anvil's own config) run through `evaluate` for `anvil doctor --security` and the built-in test that fails on any blind spot.

# Public interface

<!-- anvil:outline:start -->
- `function` `read_only_reason` - `crates/anvil-hooks/src/db_reads.rs:42`
- `class` `Verdict` - `crates/anvil-hooks/src/security_guard.rs:20`
- `function` `check_security_guard` - `crates/anvil-hooks/src/security_guard.rs:45`
- `function` `outcome_for` - `crates/anvil-hooks/src/security_guard.rs:56`
- `function` `evaluate` - `crates/anvil-hooks/src/security_guard.rs:76`
- `function` `tool_input_for` - `crates/anvil-hooks/src/security_guard.rs:116`
- `function` `bypasses_git_hooks` - `crates/anvil-hooks/src/security_guard.rs:128`
- `module` `inputs` - `crates/anvil-hooks/src/security_guard.rs:290`
- `module` `probes` - `crates/anvil-hooks/src/security_guard.rs:291`
- `class` `TextKind` - `crates/anvil-hooks/src/security_guard/inputs.rs:64`
- `class` `GuardText` - `crates/anvil-hooks/src/security_guard/inputs.rs:73`
- `function` `is_mcp_tool` - `crates/anvil-hooks/src/security_guard/inputs.rs:79`
- `function` `guard_texts` - `crates/anvil-hooks/src/security_guard/inputs.rs:85`
- `function` `protects_config` - `crates/anvil-hooks/src/security_guard/inputs.rs:105`
- `function` `collect_strings` - `crates/anvil-hooks/src/security_guard/inputs.rs:215`
- `class` `Probe` - `crates/anvil-hooks/src/security_guard/probes.rs:15`
- `class` `ProbeResult` - `crates/anvil-hooks/src/security_guard/probes.rs:24`
- `constant` `PROBES` - `crates/anvil-hooks/src/security_guard/probes.rs:36`
- `function` `run` - `crates/anvil-hooks/src/security_guard/probes.rs:91`
<!-- anvil:outline:end -->

# Invariants

- Database text is classified per statement (`shell/destructive/sql/access`): a write or schema change in a client command or a database MCP server's query field is a `database` risk; reads are none. `db_reads` approves a call that only reads (every invocation a database client with read-only statements, or a filter of its output, no output file, no script file), which `PreToolUse` returns to Claude Code as `allow` unless `prompt_database_reads` is set.
- Changes to the guard configuration always need the user, whatever the configured decisions say; reading it does not (`cat`, `grep`, `jq`, ... and the file tests `test`, `[`, `[[`), unless the same command also writes it.
- The guard inspects command text only: scripts on disk and commands built at run time are the host permission system's job.
- A command of Claude Code's `Bash` tool is parsed as POSIX (`\"` inside double quotes is an escaped quote); `PowerShell` and nested scripts keep the reading where `\"` may end the string. Claude Code's `PowerShell` tool and `powershell -Command`/`iex` scripts are read as PowerShell: a statement that starts with a variable (`$_.Name -like 'x'`) is an expression, and only `& $x` or `. $x` counts as running a program a variable names.

# Dependencies

[shell](../shell/overview.md) for lexing and the risk rules, `anvil-core` config, and `anvil-adapters`.

# Related

- [shell](../shell/overview.md)
- [roles](../roles/overview.md)
