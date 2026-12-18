---
type: Code Module
title: payload
description: "Reads hook payloads for the guards: which repository a call belongs to, which project the session belongs to, the command or file it names, and what kind of tool made it."
status: draft
generated:
  by: anvil/0.14.4
  at: "2026-12-18T13:52:47.475Z"
sources:
  - id: payload.rs
    resource: "../../../../crates/anvil-hooks/src/payload.rs"
    title: crates/anvil-hooks/src/payload.rs
    last_modified: "2026-12-15T10:30:06-04:00"
x-anvil-paths:
  - crates/anvil-hooks/src/payload.rs
x-anvil-synced-commit: 81797b0768fb
x-anvil-synced-digest: 83bf940b61f86abe
---

# Purpose

Every guard starts from the same questions about a hook payload: which repository the call is about, which project the session belongs to, what command or file it names, and whether the tool reads or writes. This module answers them once, the same way for Claude Code and Antigravity.

# Responsibilities

- Roots: `resolve_hook_root` finds the initialized repository (or git repository, or the folder itself) of a directory; `resolve_hook_targets` routes a call on a file to the initialized repository holding the file (umbrella workspaces); `session_root` is the session's project, which the guards that protect the session use instead.
- Paths: `working_dir` (the shell's folder when inside the root), `extract_target_file_path`, `extract_rel_file`, `is_within_root`, `paths_equal`.
- Commands: `extract_command_field` (`CommandLine`, `command`, `cmd`), `should_wrap_with_anvil_run`, and recognisers for circuit breaker, inspection, `anvil run` and machine-wide install commands.
- Tools: `strip_tool_namespace`, `is_read_only_tool`, `is_mutating_file_tool`.
- `Stop` payloads: `is_continuation_active` (the host's loop guard) and `is_unfinished_stop` (an Antigravity turn that has not ended).
- Not responsible for deciding anything: the guards in this crate and in `anvil-cli` do.

# Public interface

<!-- anvil:outline:start -->
- `function` `resolve_hook_targets` - `crates/anvil-hooks/src/payload.rs:28`
- `function` `working_dir` - `crates/anvil-hooks/src/payload.rs:49`
- `function` `session_root` - `crates/anvil-hooks/src/payload.rs:64`
- `function` `session_root_from` - `crates/anvil-hooks/src/payload.rs:70`
- `function` `resolve_hook_root` - `crates/anvil-hooks/src/payload.rs:83`
- `function` `paths_equal` - `crates/anvil-hooks/src/payload.rs:101`
- `function` `extract_target_file_path` - `crates/anvil-hooks/src/payload.rs:131`
- `function` `is_continuation_active` - `crates/anvil-hooks/src/payload.rs:138`
- `function` `is_unfinished_stop` - `crates/anvil-hooks/src/payload.rs:149`
- `function` `extract_command_field` - `crates/anvil-hooks/src/payload.rs:158`
- `function` `contains_shell_metacharacters` - `crates/anvil-hooks/src/payload.rs:166`
- `function` `should_wrap_with_anvil_run` - `crates/anvil-hooks/src/payload.rs:171`
- `function` `strip_tool_namespace` - `crates/anvil-hooks/src/payload.rs:259`
- `function` `is_read_only_tool` - `crates/anvil-hooks/src/payload.rs:268`
- `function` `is_mutating_file_tool` - `crates/anvil-hooks/src/payload.rs:312`
- `function` `is_circuit_status_command` - `crates/anvil-hooks/src/payload.rs:332`
- `function` `is_inspection_command` - `crates/anvil-hooks/src/payload.rs:338`
- `function` `is_machine_install_command` - `crates/anvil-hooks/src/payload.rs:351`
- `function` `is_circuit_reset_command` - `crates/anvil-hooks/src/payload.rs:373`
- `function` `is_anvil_run_command` - `crates/anvil-hooks/src/payload.rs:378`
- `function` `extract_rel_file` - `crates/anvil-hooks/src/payload.rs:466`
- `function` `is_within_root` - `crates/anvil-hooks/src/payload.rs:481`
<!-- anvil:outline:end -->

# Invariants

- `session_root` is the folder the host opened (`CLAUDE_PROJECT_DIR`, which Claude Code sets for every hook and MCP server), resolved like a `cwd`; only without it is the payload's `cwd` used. Claude Code reports the shell's current folder as `cwd`, so after a `cd` into one repository of an umbrella folder `cwd` names that repository alone.
- The routed root of `resolve_hook_targets` can be a sibling project: per-session state (isolation boundary, safe mode, orchestrator mode) is never read from it alone.
- A folder that does not exist falls back to the default root; nothing here touches the disk beyond reading metadata.

# Dependencies

`anvil-adapters` for the normalized hook input, `anvil-core::git` for the repository root walk, and `anvil-graph` so `extract_rel_file` writes repository paths the way the code graph stores them.

# Related

- [isolation](../isolation/overview.md) and [roles](../roles/overview.md), which judge a call from `session_root`.
- [shell](../shell/overview.md), which expands the commands `extract_command_field` returns.
