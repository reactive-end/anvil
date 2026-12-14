---
type: Code Module
title: isolation
description: "The project boundary: which paths outside the repository an agent may still reach, for the isolation guard and the global memory filter."
status: draft
generated:
  by: anvil/0.14.0
  at: "2026-12-14T15:05:24.809Z"
sources:
  - id: isolation.rs
    resource: "../../../../crates/anvil-core/src/isolation.rs"
    title: crates/anvil-core/src/isolation.rs
    last_modified: "2026-12-14T11:04:43-04:00"
  - id: isolation.rs-2
    resource: "../../../../crates/anvil-core/src/config/isolation.rs"
    title: crates/anvil-core/src/config/isolation.rs
    last_modified: "2026-12-14T10:23:04-04:00"
x-anvil-paths:
  - crates/anvil-core/src/isolation.rs
  - crates/anvil-core/src/config/isolation.rs
x-anvil-synced-commit: 648b01f92863
---

# Purpose

A session opened in one repository must not read or change other projects, and must not be shown another project's memories. This module decides where that boundary lies, so the `PreToolUse` guard and the memory filter apply the same rule.

# Responsibilities

- `Isolation::for_repo`: the repository plus the OS temporary folder and the shared scratch folders `/tmp` and `/var/tmp` (Git Bash has them on Windows too), Claude Code's own folder (`~/.claude`, except other projects' memories under `~/.claude/projects/`), toolchains and package caches (`~/.cargo`, `~/.gradle`, `~/.npm`, ...), system folders, home dotfiles, Claude Code's `permissions.additionalDirectories`, and the user's `isolation.allow`.
- `resolve`: turns an operand into an absolute path (quotes, `~`, Git Bash `/c/...` drives, `.` and `..`); a path with a variable is unknown and left alone.
- `foreign_paths_in`: absolute paths in free text that fall outside the boundary (used on memory text).
- `config/isolation`: the `isolation` section (`mode`: `ask`, `deny`, `off`; `allow`).
- Not responsible for deciding what happens to a call: the guard in `anvil-hooks` asks or refuses.

# Public interface

<!-- anvil:outline:start -->
- `class` `IsolationMode` - `crates/anvil-core/src/config/isolation.rs:9`
- `method` `as_str` - `crates/anvil-core/src/config/isolation.rs:20`
- `class` `IsolationConfig` - `crates/anvil-core/src/config/isolation.rs:31`
- `method` `is_default` - `crates/anvil-core/src/config/isolation.rs:41`
- `class` `Isolation` - `crates/anvil-core/src/isolation.rs:84`
- `method` `for_repo` - `crates/anvil-core/src/isolation.rs:94`
- `method` `with_machine` - `crates/anvil-core/src/isolation.rs:102`
- `method` `root` - `crates/anvil-core/src/isolation.rs:135`
- `method` `home` - `crates/anvil-core/src/isolation.rs:140`
- `method` `allows` - `crates/anvil-core/src/isolation.rs:145`
- `method` `resolve` - `crates/anvil-core/src/isolation.rs:167`
- `method` `foreign_paths_in` - `crates/anvil-core/src/isolation.rs:173`
- `function` `claude_project_name` - `crates/anvil-core/src/isolation.rs:195`
- `function` `resolve` - `crates/anvil-core/src/isolation.rs:226`
- `function` `normalize` - `crates/anvil-core/src/isolation.rs:247`
<!-- anvil:outline:end -->

# Invariants

- `with_machine` takes the temporary folders as given: `for_repo` adds `/tmp` and `/var/tmp` there, not to the fixed system folders, so tests whose projects live under `/tmp` can build a boundary without them.

- Paths are compared lexically, case-insensitively on Windows; nothing touches the disk except reading Claude Code's settings files.
- Only the user widens the boundary: `isolation.allow` lives in `.harness/config.json`, which the security guard protects.
- Claude Code names a project's folder by its path with every non-alphanumeric character replaced by `-` (`claude_project_name`); only that folder of `~/.claude/projects/` is inside.

# Dependencies

`config` (the `isolation` section) and `user_config::home_dir`.

# Related

- [config](../config/overview.md)
- [isolation guard](../../anvil-hooks/isolation/overview.md)
- [memory integrity](../../anvil-memory/integrity/overview.md)
