---
type: Code Module
title: cli
description: "The `clap` definition of the `anvil` command line: top-level commands and the nested subcommands grouped by area."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:07.959Z"
sources:
  - id: cli
    resource: "../../../../crates/anvil-cli/src/cli/"
    title: crates/anvil-cli/src/cli/**
    last_modified: "2026-12-21T19:22:56-04:00"
  - id: cli.rs
    resource: "../../../../crates/anvil-cli/src/cli.rs"
    title: crates/anvil-cli/src/cli.rs
    last_modified: "2026-12-21T19:22:56-04:00"
x-anvil-paths:
  - crates/anvil-cli/src/cli/**
  - crates/anvil-cli/src/cli.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 0933040b6b20362d
---

# Purpose

Keeps every command, flag, and help text in one place, apart from the code that runs them, so `anvil --help` and the dispatcher agree.

# Responsibilities

- `cli.rs`: the top-level `Command` enum and global flags.
- `subcmds/project.rs`: plugins, Sonar, checkpoints, worktrees, specs, Code Mode, docs, prerequisites, architecture, prompts, the database, issues.
- `subcmds/quality.rs`: the security guard, QA, context packs, the daemon, orchestrator mode, reviews.
- `subcmds/knowledge.rs`: the code graph, memory, tasks, the ratchet, the circuit breaker.
- Not responsible for behaviour: [commands](../commands/overview.md) executes each variant.
- `subcmds/quality.rs` also holds `eval`, `loop` and `pin`; `doctor` gained `--security` and `--json`; `mem save` takes its arguments boxed (`MemSaveArgs`) with repeatable `--quote FILE::TEXT`.

# Public interface

<!-- anvil:outline:start -->
- `module` `subcmds` - `crates/anvil-cli/src/cli.rs:3`
- `class` `Cli` - `crates/anvil-cli/src/cli.rs:39`
- `class` `SearchArgs` - `crates/anvil-cli/src/cli.rs:54`
- `class` `GrepArgs` - `crates/anvil-cli/src/cli.rs:73`
- `class` `Command` - `crates/anvil-cli/src/cli.rs:123`
- `class` `GraphSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:6`
- `class` `MemSaveArgs` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:62`
- `class` `MemSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:94`
- `class` `TasksSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:149`
- `class` `RatchetSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:296`
- `class` `CircuitSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:361`
- `class` `PluginSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:6`
- `class` `SonarSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:20`
- `class` `CheckpointSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:49`
- `class` `WorktreeSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:64`
- `class` `SpecSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:82`
- `class` `CodeSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:92`
- `class` `DocsSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:102`
- `class` `PrereqsSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:186`
- `class` `ArchitectureSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:211`
- `class` `PromptSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:240`
- `class` `DbSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:266`
- `class` `AgySubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:302`
- `class` `UpdateArgs` - `crates/anvil-cli/src/cli/subcmds/project.rs:353`
- `class` `IssueSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:368`
- `class` `GuardSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:6`
- `class` `QaSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:36`
- `class` `ContextSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:122`
- `class` `DaemonSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:133`
- `class` `SafeModeSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:150`
- `class` `BriefSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:164`
- `class` `EvalSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:178`
- `class` `LoopSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:191`
- `class` `CanarySubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:226`
- `class` `PinSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:240`
- `class` `OrchestratorSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:259`
- `class` `ReviewSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:304`
<!-- anvil:outline:end -->

# Invariants

- Every variant has a matching arm in the dispatcher of [commands](../commands/overview.md).
- `tasks update --verify <cmd>` sets the command `tasks verify` runs, through a progress entry (task `meta.json` never changes).

# Dependencies

`clap` and the [ui](../ui/overview.md) styling used in help output.

# Related

- [commands](../commands/overview.md)
- [ui](../ui/overview.md)
