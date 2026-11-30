---
type: Code Module
title: commands
description: "105 source files, 330 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:31:43.358Z"
x-anvil-paths:
  - crates/anvil-cli/src/commands/**
  - crates/anvil-cli/src/commands.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: 61f76652c8de5685
---
# commands

## Purpose

105 source files, 330 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `agy` - `crates/anvil-cli/src/commands.rs:3`
- `module` `architecture` - `crates/anvil-cli/src/commands.rs:4`
- `module` `check` - `crates/anvil-cli/src/commands.rs:5`
- `module` `checkpoint` - `crates/anvil-cli/src/commands.rs:6`
- `module` `circuit` - `crates/anvil-cli/src/commands.rs:7`
- `module` `code` - `crates/anvil-cli/src/commands.rs:8`
- `module` `context` - `crates/anvil-cli/src/commands.rs:9`
- `module` `daemon` - `crates/anvil-cli/src/commands.rs:10`
- `module` `db` - `crates/anvil-cli/src/commands.rs:11`
- `module` `deps` - `crates/anvil-cli/src/commands.rs:12`
- `module` `diff` - `crates/anvil-cli/src/commands.rs:13`
- `module` `docs` - `crates/anvil-cli/src/commands.rs:14`
- `module` `doctor` - `crates/anvil-cli/src/commands.rs:15`
- `module` `graph` - `crates/anvil-cli/src/commands.rs:16`
- `module` `grep` - `crates/anvil-cli/src/commands.rs:17`
- `module` `guard` - `crates/anvil-cli/src/commands.rs:18`
- `module` `hook` - `crates/anvil-cli/src/commands.rs:19`
- `module` `impact` - `crates/anvil-cli/src/commands.rs:20`
- `module` `init` - `crates/anvil-cli/src/commands.rs:21`
- `module` `mcp` - `crates/anvil-cli/src/commands.rs:22`
- `module` `mem` - `crates/anvil-cli/src/commands.rs:23`
- `module` `orchestrator` - `crates/anvil-cli/src/commands.rs:24`
- `module` `plugin` - `crates/anvil-cli/src/commands.rs:25`
- `module` `prereqs` - `crates/anvil-cli/src/commands.rs:26`
- `module` `prompt` - `crates/anvil-cli/src/commands.rs:27`
- `module` `qa` - `crates/anvil-cli/src/commands.rs:28`
- `module` `ratchet` - `crates/anvil-cli/src/commands.rs:29`
- `module` `readiness` - `crates/anvil-cli/src/commands.rs:30`
- `module` `review` - `crates/anvil-cli/src/commands.rs:31`
- `module` `run` - `crates/anvil-cli/src/commands.rs:32`
- `module` `safe_mode` - `crates/anvil-cli/src/commands.rs:33`
- `module` `search` - `crates/anvil-cli/src/commands.rs:34`
- `module` `sonar` - `crates/anvil-cli/src/commands.rs:35`
- `module` `spec` - `crates/anvil-cli/src/commands.rs:36`
- `module` `stats` - `crates/anvil-cli/src/commands.rs:37`
- `module` `sync` - `crates/anvil-cli/src/commands.rs:38`
- `module` `tasks` - `crates/anvil-cli/src/commands.rs:39`
- `module` `worktree` - `crates/anvil-cli/src/commands.rs:40`
- `class` `ExitCodeError` - `crates/anvil-cli/src/commands.rs:52`
- `method` `silent` - `crates/anvil-cli/src/commands.rs:58`
- `method` `with_message` - `crates/anvil-cli/src/commands.rs:62`
- `function` `dispatch` - `crates/anvil-cli/src/commands.rs:79`
- `function` `resolve_repo_root` - `crates/anvil-cli/src/commands.rs:146`
- `function` `execute` - `crates/anvil-cli/src/commands/agy.rs:20`
- `typealias` `Snapshot` - `crates/anvil-cli/src/commands/agy/changes.rs:13`
- `function` `snapshot` - `crates/anvil-cli/src/commands/agy/changes.rs:16`
- `function` `changed_between` - `crates/anvil-cli/src/commands/agy/changes.rs:33`
- `function` `status` - `crates/anvil-cli/src/commands/agy/hooks.rs:13`
- `class` `AgyModel` - `crates/anvil-cli/src/commands/agy/models.rs:23`
- `class` `AgyFamily` - `crates/anvil-cli/src/commands/agy/models.rs:30`
- `method` `executor_value` - `crates/anvil-cli/src/commands/agy/models.rs:38`
- `function` `available_models` - `crates/anvil-cli/src/commands/agy/models.rs:51`
- `function` `available_families` - `crates/anvil-cli/src/commands/agy/models.rs:56`
- `function` `print` - `crates/anvil-cli/src/commands/agy/models.rs:61`
- `class` `RunArgs` - `crates/anvil-cli/src/commands/agy/run.rs:39`
- `function` `execute` - `crates/anvil-cli/src/commands/agy/run.rs:75`
- `function` `result` - `crates/anvil-cli/src/commands/agy/run.rs:105`
- `function` `execute` - `crates/anvil-cli/src/commands/architecture.rs:17`
- `function` `run` - `crates/anvil-cli/src/commands/architecture/check.rs:34`
- `function` `run` - `crates/anvil-cli/src/commands/architecture/show.rs:53`
- ... and 272 more exported symbols
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
