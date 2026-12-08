---
type: Code Module
title: cli
description: "The `clap` definition of the `anvil` command line: top-level commands and the nested subcommands grouped by area."
status: draft
generated:
  by: anvil/0.12.3
  at: "2026-12-08T13:55:33.625Z"
sources:
  - id: cli
    resource: "../../../../crates/anvil-cli/src/cli/"
    title: crates/anvil-cli/src/cli/**
    last_modified: "2026-12-08T09:55:28-04:00"
  - id: cli.rs
    resource: "../../../../crates/anvil-cli/src/cli.rs"
    title: crates/anvil-cli/src/cli.rs
    last_modified: "2026-12-08T09:55:28-04:00"
x-anvil-paths:
  - crates/anvil-cli/src/cli/**
  - crates/anvil-cli/src/cli.rs
x-anvil-synced-commit: 2e238fae41dc
---

# Purpose

Keeps every command, flag, and help text in one place, apart from the code that runs them, so `anvil --help` and the dispatcher agree.

# Responsibilities

- `cli.rs`: the top-level `Command` enum and global flags.
- `subcmds/project.rs`: plugins, Sonar, checkpoints, worktrees, specs, Code Mode, docs, prerequisites, architecture, prompts, the database, issues.
- `subcmds/quality.rs`: the security guard, QA, context packs, the daemon, orchestrator mode, reviews.
- `subcmds/knowledge.rs`: the code graph, memory, tasks, the ratchet, the circuit breaker.
- Not responsible for behaviour: [commands](../commands/overview.md) executes each variant.

# Public interface

<!-- anvil:outline:start -->
- `module` `subcmds` - `crates/anvil-cli/src/cli.rs:3`
- `class` `Cli` - `crates/anvil-cli/src/cli.rs:38`
- `class` `SearchArgs` - `crates/anvil-cli/src/cli.rs:53`
- `class` `GrepArgs` - `crates/anvil-cli/src/cli.rs:72`
- `class` `Command` - `crates/anvil-cli/src/cli.rs:122`
- `class` `GraphSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:6`
- `class` `MemSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:61`
- `class` `TasksSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:128`
- `class` `RatchetSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:272`
- `class` `CircuitSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:314`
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
- `class` `OrchestratorSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:178`
- `class` `ReviewSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:223`
<!-- anvil:outline:end -->

# Invariants

- Every variant has a matching arm in the dispatcher of [commands](../commands/overview.md).
- `tasks update --verify <cmd>` sets the command `tasks verify` runs, through a progress entry (task `meta.json` never changes).

# Dependencies

`clap` and the [ui](../ui/overview.md) styling used in help output.

# Related

- [commands](../commands/overview.md)
- [ui](../ui/overview.md)
