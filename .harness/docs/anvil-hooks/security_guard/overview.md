---
type: Code Module
title: security_guard
description: "PreToolUse security guard: asks before destructive shell commands, protects secret files and generated Godot metadata, and keeps its own configuration out of the agent's reach."
status: draft
generated:
  by: anvil/0.12.2
  at: "2026-12-01T22:10:11.399Z"
sources:
  - id: security_guard
    resource: "../../../../crates/anvil-hooks/src/security_guard/"
    title: crates/anvil-hooks/src/security_guard/**
    last_modified: "2026-12-01T16:51:17-04:00"
  - id: security_guard.rs
    resource: "../../../../crates/anvil-hooks/src/security_guard.rs"
    title: crates/anvil-hooks/src/security_guard.rs
    last_modified: "2026-12-01T16:51:17-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/security_guard/**
  - crates/anvil-hooks/src/security_guard.rs
x-anvil-synced-commit: 80ef9206a780
x-anvil-synced-digest: 2b54f9f55ac4b750
---

# Purpose

Agents run shell commands quickly and sometimes destructively; the guard stops the accidents (a forced push, deleting tracked work, reading a credentials file) before they happen.

# Responsibilities

- `security_guard.rs`: the decision for shell commands and file tools.
- `inputs`: the text the guard inspects beyond a plain command, and its self-protection rules.

# Public interface

<!-- anvil:outline:start -->
- `class` `Verdict` - `crates/anvil-hooks/src/security_guard.rs:20`
- `function` `check_security_guard` - `crates/anvil-hooks/src/security_guard.rs:45`
- `function` `outcome_for` - `crates/anvil-hooks/src/security_guard.rs:56`
- `function` `evaluate` - `crates/anvil-hooks/src/security_guard.rs:76`
- `function` `tool_input_for` - `crates/anvil-hooks/src/security_guard.rs:116`
- `function` `bypasses_git_hooks` - `crates/anvil-hooks/src/security_guard.rs:128`
- `class` `TextKind` - `crates/anvil-hooks/src/security_guard/inputs.rs:61`
- `class` `GuardText` - `crates/anvil-hooks/src/security_guard/inputs.rs:70`
- `function` `is_mcp_tool` - `crates/anvil-hooks/src/security_guard/inputs.rs:76`
- `function` `guard_texts` - `crates/anvil-hooks/src/security_guard/inputs.rs:82`
- `function` `protects_config` - `crates/anvil-hooks/src/security_guard/inputs.rs:102`
- `function` `collect_strings` - `crates/anvil-hooks/src/security_guard/inputs.rs:212`
<!-- anvil:outline:end -->

# Invariants

- Changes to the guard configuration always need the user, whatever the configured decisions say.
- The guard inspects command text only: scripts on disk and commands built at run time are the host permission system's job.
- A command of Claude Code's `Bash` tool is parsed as POSIX (`\"` inside double quotes is an escaped quote); `PowerShell` and nested scripts keep the reading where `\"` may end the string. Claude Code's `PowerShell` tool and `powershell -Command`/`iex` scripts are read as PowerShell: a statement that starts with a variable (`$_.Name -like 'x'`) is an expression, and only `& $x` or `. $x` counts as running a program a variable names.

# Dependencies

[shell](../shell/overview.md) for lexing and the risk rules, `anvil-core` config, and `anvil-adapters`.

# Related

- [shell](../shell/overview.md)
- [roles](../roles/overview.md)
