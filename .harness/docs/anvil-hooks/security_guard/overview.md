---
type: Code Module
title: security_guard
description: "PreToolUse security guard: asks before destructive shell commands, protects secret files and generated Godot metadata, and keeps its own configuration out of the agent's reach."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:13.623Z"
sources:
  - id: security_guard
    resource: "../../../../crates/anvil-hooks/src/security_guard/"
    title: crates/anvil-hooks/src/security_guard/**
    last_modified: "2026-12-21T19:22:56-04:00"
  - id: security_guard.rs
    resource: "../../../../crates/anvil-hooks/src/security_guard.rs"
    title: crates/anvil-hooks/src/security_guard.rs
    last_modified: "2026-12-21T19:22:56-04:00"
  - id: db_reads.rs
    resource: "../../../../crates/anvil-hooks/src/db_reads.rs"
    title: crates/anvil-hooks/src/db_reads.rs
    last_modified: "2026-12-14T10:23:04-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/security_guard/**
  - crates/anvil-hooks/src/security_guard.rs
  - crates/anvil-hooks/src/db_reads.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: b1b1d3935c65ad9f
---

# Purpose

Agents run shell commands quickly and sometimes destructively; the guard stops the accidents (a forced push, deleting tracked work, reading a credentials file) before they happen.

# Responsibilities

- `security_guard.rs`: the decision for shell commands and file tools.
- `inputs`: the text the guard inspects beyond a plain command.
- `protected`: the guard's self-protection, matched by the path a command writes, moves or deletes (never by the text it writes): the guard's own files, `.harness/rules/`, the settings that run Anvil's hooks, `.git/hooks/`, the `anvil` binary, and the folders that hold them; also the commands reserved for the user (`protected/commands`). An edit of Claude Code's settings passes unless it leaves fewer Anvil hooks (`protected/host_settings`).
- `secret_files`: secret files named by a file tool, a `Grep` glob, or a path field of any MCP tool.
- `probes`: attack probes (wrapper shells, `eval`, `cd` before a deletion, `find -delete`, `xargs`, Python, Node and Perl one-liners, base64 payloads, piped installers, PowerShell, secret files, Anvil's own files) run through `evaluate` for `anvil doctor --security` and the built-in test that fails on any blind spot.
- `properties` (tests): generated wrappers, nesting and spellings of dangerous and routine commands; each
  must be judged as the plain command is, and no text may make the guard panic or hang.

# Public interface

<!-- anvil:outline:start -->
- `function` `read_only_reason` - `crates/anvil-hooks/src/db_reads.rs:42`
- `class` `Verdict` - `crates/anvil-hooks/src/security_guard.rs:21`
- `function` `check_security_guard` - `crates/anvil-hooks/src/security_guard.rs:48`
- `function` `outcome_for` - `crates/anvil-hooks/src/security_guard.rs:60`
- `function` `evaluate` - `crates/anvil-hooks/src/security_guard.rs:79`
- `function` `tool_input_for` - `crates/anvil-hooks/src/security_guard.rs:120`
- `function` `bypasses_git_hooks` - `crates/anvil-hooks/src/security_guard.rs:133`
- `module` `inputs` - `crates/anvil-hooks/src/security_guard.rs:285`
- `module` `probes` - `crates/anvil-hooks/src/security_guard.rs:286`
- `function` `call` - `crates/anvil-hooks/src/security_guard/bypass_tests.rs:5`
- `class` `TextKind` - `crates/anvil-hooks/src/security_guard/inputs.rs:13`
- `class` `GuardText` - `crates/anvil-hooks/src/security_guard/inputs.rs:22`
- `function` `is_mcp_tool` - `crates/anvil-hooks/src/security_guard/inputs.rs:28`
- `function` `guard_texts` - `crates/anvil-hooks/src/security_guard/inputs.rs:34`
- `function` `collect_strings` - `crates/anvil-hooks/src/security_guard/inputs.rs:54`
- `class` `Probe` - `crates/anvil-hooks/src/security_guard/probes.rs:15`
- `class` `ProbeResult` - `crates/anvil-hooks/src/security_guard/probes.rs:24`
- `constant` `PROBES` - `crates/anvil-hooks/src/security_guard/probes.rs:36`
- `method` `is_irreversible` - `crates/anvil-hooks/src/security_guard/probes.rs:149`
- `function` `run` - `crates/anvil-hooks/src/security_guard/probes.rs:157`
- `function` `describe` - `crates/anvil-hooks/src/security_guard/protected.rs:75`
- `function` `describe` - `crates/anvil-hooks/src/security_guard/protected/commands.rs:131`
- `function` `git_only_reads` - `crates/anvil-hooks/src/security_guard/protected/commands.rs:185`
- `function` `only_reads` - `crates/anvil-hooks/src/security_guard/protected/commands.rs:190`
- `function` `weakens_hooks` - `crates/anvil-hooks/src/security_guard/protected/host_settings.rs:16`
- `function` `describe` - `crates/anvil-hooks/src/security_guard/secret_files.rs:20`
- `function` `is_file_read_tool` - `crates/anvil-hooks/src/security_guard/secret_files.rs:36`
<!-- anvil:outline:end -->

# Invariants

- With safe mode off a category that would ask runs, except what cannot be undone (`Risk::catastrophic`), secrets and opaque code, which are refused. `anvil doctor --security` says how many probes would run because of it.
- A relative path is judged in the directory its command runs in, starting from the hook's `cwd`.
- Database text is classified per statement (`shell/destructive/sql/access`): a write or schema change in a client command or a database MCP server's query field is a `database` risk; reads are none. `db_reads` approves a call that only reads (every invocation a database client with read-only statements, or a filter of its output, no output file, no script file), which `PreToolUse` returns to Claude Code as `allow` unless `prompt_database_reads` is set.
- What leaves the machine is the `outbound` category (`shell/outbound`): uploads of files or the
  environment, pushes to an address that is not a configured remote, publishing, and merging. Sending
  files or the environment, publishing and making code public cannot be undone, so they are refused
  with safe mode off.
- A pattern counts as a guard file only when it can match its whole name: after a `cd` nobody can follow,
  `*darwin*` is no `config.json`, and `*.json` may be.
- Changes to the guard configuration always need the user, whatever the configured decisions say; reading it does not, unless the same command also writes it. A program not known to only read (`protected/commands`) counts as a writer of the guard files it names. Copies under a temporary folder are not this project's.
- The guard inspects command text only: scripts on disk and commands built at run time are the host permission system's job.
- A command of Claude Code's `Bash` tool is parsed as POSIX (`\"` inside double quotes is an escaped quote); `PowerShell` and nested scripts keep the reading where `\"` may end the string. Claude Code's `PowerShell` tool and `powershell -Command`/`iex` scripts are read as PowerShell: a statement that starts with a variable (`$_.Name -like 'x'`) is an expression, and only `& $x` or `. $x` counts as running a program a variable names.

# Dependencies

[shell](../shell/overview.md) for lexing and the risk rules, `anvil-core` config, and `anvil-adapters`.

# Related

- [shell](../shell/overview.md)
- [roles](../roles/overview.md)
