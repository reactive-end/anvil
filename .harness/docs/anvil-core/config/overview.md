---
type: Code Module
title: config
description: "19 source files, 168 exported symbols."
status: draft
generated:
  by: anvil/0.10.0
  at: "2026-11-30T22:14:29.201Z"
x-anvil-paths:
  - crates/anvil-core/src/config/**
  - crates/anvil-core/src/config.rs
x-anvil-synced-commit: 832dbbd517c1
x-anvil-synced-digest: b0b7ddfdc4a30917
---
# config

## Purpose

19 source files, 168 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `architecture` - `crates/anvil-core/src/config.rs:3`
- `module` `db` - `crates/anvil-core/src/config.rs:4`
- `module` `docs` - `crates/anvil-core/src/config.rs:5`
- `module` `orchestrator` - `crates/anvil-core/src/config.rs:6`
- `module` `prereqs` - `crates/anvil-core/src/config.rs:7`
- `module` `prompt_assist` - `crates/anvil-core/src/config.rs:8`
- `module` `qa` - `crates/anvil-core/src/config.rs:9`
- `module` `search` - `crates/anvil-core/src/config.rs:10`
- `module` `security_guard` - `crates/anvil-core/src/config.rs:11`
- `module` `self_update` - `crates/anvil-core/src/config.rs:12`
- `class` `SubrepoConfig` - `crates/anvil-core/src/config.rs:38`
- `class` `TierBudgets` - `crates/anvil-core/src/config.rs:51`
- `method` `tier1_timeout` - `crates/anvil-core/src/config.rs:80`
- `class` `WebQaDriver` - `crates/anvil-core/src/config.rs:88`
- `class` `MobileQaDriver` - `crates/anvil-core/src/config.rs:100`
- `class` `QaDriverConfig` - `crates/anvil-core/src/config.rs:111`
- `class` `BoundaryRule` - `crates/anvil-core/src/config.rs:120`
- `class` `SonarConfig` - `crates/anvil-core/src/config.rs:130`
- `class` `TokenGuardConfig` - `crates/anvil-core/src/config.rs:160`
- `class` `AnvilConfig` - `crates/anvil-core/src/config.rs:193`
- `method` `duplication_window` - `crates/anvil-core/src/config.rs:298`
- `method` `path` - `crates/anvil-core/src/config.rs:303`
- `method` `load` - `crates/anvil-core/src/config.rs:308`
- `method` `load_or_default` - `crates/anvil-core/src/config.rs:322`
- `method` `save` - `crates/anvil-core/src/config.rs:331`
- `module` `detect` - `crates/anvil-core/src/config/architecture.rs:11`
- `module` `guidance` - `crates/anvil-core/src/config/architecture.rs:12`
- `module` `presets` - `crates/anvil-core/src/config/architecture.rs:13`
- `module` `rules` - `crates/anvil-core/src/config/architecture.rs:14`
- `constant` `DEFAULT_SOURCE_ROOT` - `crates/anvil-core/src/config/architecture.rs:27`
- `constant` `REPO_LABEL` - `crates/anvil-core/src/config/architecture.rs:30`
- `class` `ArchitectureStyle` - `crates/anvil-core/src/config/architecture.rs:37`
- `constant` `ALL` - `crates/anvil-core/src/config/architecture.rs:50`
- `method` `as_str` - `crates/anvil-core/src/config/architecture.rs:61`
- `method` `label` - `crates/anvil-core/src/config/architecture.rs:74`
- `class` `ArchitectureSetting` - `crates/anvil-core/src/config/architecture.rs:115`
- `class` `ArchitectureConfig` - `crates/anvil-core/src/config/architecture.rs:131`
- `method` `is_default` - `crates/anvil-core/src/config/architecture.rs:141`
- `class` `ArchTarget` - `crates/anvil-core/src/config/architecture.rs:155`
- `method` `label` - `crates/anvil-core/src/config/architecture.rs:165`
- `method` `source_dir` - `crates/anvil-core/src/config/architecture.rs:170`
- `method` `architecture_all_targets` - `crates/anvil-core/src/config/architecture.rs:191`
- `method` `architecture_targets` - `crates/anvil-core/src/config/architecture.rs:202`
- `method` `architecture_rules` - `crates/anvil-core/src/config/architecture.rs:209`
- `method` `set_architecture` - `crates/anvil-core/src/config/architecture.rs:214`
- `class` `Confidence` - `crates/anvil-core/src/config/architecture/detect.rs:20`
- `method` `as_str` - `crates/anvil-core/src/config/architecture/detect.rs:27`
- `class` `Suggestion` - `crates/anvil-core/src/config/architecture/detect.rs:38`
- `method` `describe` - `crates/anvil-core/src/config/architecture/detect.rs:50`
- `function` `client_app_stack` - `crates/anvil-core/src/config/architecture/detect.rs:72`
- `function` `detect_style` - `crates/anvil-core/src/config/architecture/detect.rs:130`
- `function` `guidance` - `crates/anvil-core/src/config/architecture/guidance.rs:8`
- `function` `architecture_lines` - `crates/anvil-core/src/config/architecture/guidance.rs:36`
- `function` `expand` - `crates/anvil-core/src/config/architecture/presets.rs:52`
- `constant` `RULE_PREFIX` - `crates/anvil-core/src/config/architecture/rules.rs:6`
- `class` `ArchRule` - `crates/anvil-core/src/config/architecture/rules.rs:10`
- `class` `ArchRuleKind` - `crates/anvil-core/src/config/architecture/rules.rs:19`
- `class` `ModuleIsolation` - `crates/anvil-core/src/config/architecture/rules.rs:30`
- `method` `describe` - `crates/anvil-core/src/config/architecture/rules.rs:45`
- `function` `violation_message` - `crates/anvil-core/src/config/architecture/rules.rs:71`
- ... and 113 more exported symbols
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
