---
type: Code Module
title: cli
description: "5 source files, 28 exported symbols."
status: draft
generated:
  by: anvil/0.10.0
  at: "2026-11-30T22:25:16.301Z"
x-anvil-paths:
  - crates/anvil-cli/src/cli/**
  - crates/anvil-cli/src/cli.rs
x-anvil-synced-commit: 781e82fb9346
x-anvil-synced-digest: 9459594865fc6cfc
---
# cli

## Purpose

5 source files, 28 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `subcmds` - `crates/anvil-cli/src/cli.rs:3`
- `class` `Cli` - `crates/anvil-cli/src/cli.rs:38`
- `class` `SearchArgs` - `crates/anvil-cli/src/cli.rs:53`
- `class` `GrepArgs` - `crates/anvil-cli/src/cli.rs:72`
- `class` `Command` - `crates/anvil-cli/src/cli.rs:122`
- `class` `GraphSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:6`
- `class` `MemSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:61`
- `class` `TasksSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:128`
- `class` `RatchetSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:269`
- `class` `CircuitSubcmd` - `crates/anvil-cli/src/cli/subcmds/knowledge.rs:311`
- `class` `PluginSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:6`
- `class` `SonarSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:20`
- `class` `CheckpointSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:49`
- `class` `WorktreeSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:64`
- `class` `SpecSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:82`
- `class` `CodeSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:92`
- `class` `DocsSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:102`
- `class` `PrereqsSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:171`
- `class` `ArchitectureSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:196`
- `class` `PromptSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:225`
- `class` `DbSubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:251`
- `class` `AgySubcmd` - `crates/anvil-cli/src/cli/subcmds/project.rs:287`
- `class` `UpdateArgs` - `crates/anvil-cli/src/cli/subcmds/project.rs:338`
- `class` `GuardSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:6`
- `class` `QaSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:36`
- `class` `ContextSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:122`
- `class` `DaemonSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:133`
- `class` `SafeModeSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:150`
- `class` `OrchestratorSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:164`
- `class` `ReviewSubcmd` - `crates/anvil-cli/src/cli/subcmds/quality.rs:209`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
