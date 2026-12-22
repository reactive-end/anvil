---
type: Code Module
title: config
description: "Schema and persistence of `.harness/config.json`: stacks, tools, rules, architecture, docs, QA, database, search, prerequisites, orchestrator, and the security guard."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:40.371Z"
sources:
  - id: config
    resource: "../../../../crates/anvil-core/src/config/"
    title: crates/anvil-core/src/config/**
    last_modified: "2026-12-15T10:30:06-04:00"
  - id: config.rs
    resource: "../../../../crates/anvil-core/src/config.rs"
    title: crates/anvil-core/src/config.rs
    last_modified: "2026-12-15T00:41:45-04:00"
x-anvil-paths:
  - crates/anvil-core/src/config/**
  - crates/anvil-core/src/config.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 9ca12c5ee3750315
---

# Purpose

Every Anvil component reads its settings from one typed configuration, so defaults, validation, and serialization live in one place.

# Responsibilities

- `config.rs`: `AnvilConfig`, loading, saving, and the derived values that are never serialized (detected root entries).
- One file per section: `db`, `qa`, `docs`, `search`, `prereqs`, `architecture`, `orchestrator`, `security_guard`, `isolation`, `commit_intent`, `share`, `prompt_assist`, `self_update`, `issues`, `replies`, `rules`, `presets`, `guidance`, `kinds`, `detect`, and the serde `defaults`.
- Not responsible for the user's global settings: `user_config` keeps those in `~/.anvil/config.json` (prompt assist, self-update, issue filing, brief replies, and the default `docs.language` a repository without its own falls back to).
- `docs`: `remind_on_edit`, `suggest_on_task_done` and `require_on_stop` (all on by default: reminders when a documented file is edited, docs steps returned when a finished task closes, `Stop` held once for a large undocumented change; the last one needs `suggest_on_task_done`), `project`, `language`.
- `search.cascade`: `enforce` denies a code search for words not looked up yet this turn, `advise` queues a hint, `off`.
- `kinds`: `AdapterTarget` with its `as_str` spelling (`all`, `claude`, `antigravity`, ...).
- `isolation`: `mode` (`ask` by default, `deny`, `off`) and `allow` (extra folders a session may read); see [isolation](../isolation/overview.md).
- `commit_intent`: `enabled` (on by default) and `mass_deletions` (20), from which a commit must state how many files it removes; see [commit_intent](../commit_intent/overview.md).
- `share`: `skills` and `tasks` (both off by default: the skills `anvil sync` writes and the task ledger stay local to each clone; on keeps them committed).
- `security_guard.prompt_database_reads`: off by default, so read-only database queries pass without a prompt; on asks for them like any database call.
- `hooks`: `fail_closed` (gating hooks block when they fail; on by default, off for teammates without Anvil) and `compress_output_lines` (shell output past it reaches the model shortened; `0` turns it off).

# Public interface

<!-- anvil:outline:start -->
- `module` `architecture` - `crates/anvil-core/src/config.rs:3`
- `module` `commit_intent` - `crates/anvil-core/src/config.rs:4`
- `module` `db` - `crates/anvil-core/src/config.rs:5`
- `module` `docs` - `crates/anvil-core/src/config.rs:6`
- `module` `hooks` - `crates/anvil-core/src/config.rs:7`
- `module` `isolation` - `crates/anvil-core/src/config.rs:8`
- `module` `issues` - `crates/anvil-core/src/config.rs:9`
- `module` `orchestrator` - `crates/anvil-core/src/config.rs:10`
- `module` `prereqs` - `crates/anvil-core/src/config.rs:11`
- `module` `prompt_assist` - `crates/anvil-core/src/config.rs:12`
- `module` `qa` - `crates/anvil-core/src/config.rs:13`
- `module` `replies` - `crates/anvil-core/src/config.rs:14`
- `module` `search` - `crates/anvil-core/src/config.rs:15`
- `module` `security_guard` - `crates/anvil-core/src/config.rs:16`
- `module` `self_update` - `crates/anvil-core/src/config.rs:17`
- `module` `share` - `crates/anvil-core/src/config.rs:18`
- `constant` `LAST_GOOD_FILE` - `crates/anvil-core/src/config.rs:44`
- `class` `SubrepoConfig` - `crates/anvil-core/src/config.rs:48`
- `class` `TierBudgets` - `crates/anvil-core/src/config.rs:61`
- `method` `tier1_timeout` - `crates/anvil-core/src/config.rs:90`
- `class` `WebQaDriver` - `crates/anvil-core/src/config.rs:98`
- `class` `MobileQaDriver` - `crates/anvil-core/src/config.rs:110`
- `class` `QaDriverConfig` - `crates/anvil-core/src/config.rs:121`
- `class` `BoundaryRule` - `crates/anvil-core/src/config.rs:130`
- `class` `SonarConfig` - `crates/anvil-core/src/config.rs:140`
- `class` `TokenGuardConfig` - `crates/anvil-core/src/config.rs:170`
- `class` `DetectedRootEntries` - `crates/anvil-core/src/config.rs:204`
- `class` `AnvilConfig` - `crates/anvil-core/src/config.rs:216`
- `method` `duplication_window` - `crates/anvil-core/src/config.rs:342`
- `method` `path` - `crates/anvil-core/src/config.rs:347`
- `method` `load` - `crates/anvil-core/src/config.rs:352`
- `method` `load_or_default` - `crates/anvil-core/src/config.rs:378`
- `method` `keep_last_good` - `crates/anvil-core/src/config.rs:388`
- `method` `load_last_good` - `crates/anvil-core/src/config.rs:399`
- `method` `save` - `crates/anvil-core/src/config.rs:405`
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
- ... and 149 more exported symbols
<!-- anvil:outline:end -->

# Invariants

- Unknown or missing fields fall back to defaults, so an older config keeps loading.
- Values derived at load time (such as the root files of detected stacks) are never written back.
- A `config.json` that does not parse is an error for commands. Hooks fall back to the last one
  that worked (`keep_last_good` writes it under `.harness/.state/`, `load_last_good` reads it), so
  a typo does not reset the guard and the gates to their defaults.
- The user's `update.mode` and `issues.mode` default to `notify` and `confirm`: installing a
  release or publishing a report unasked is opt-in.

# Dependencies

`serde`/`serde_json` and the [stack_detector](../stack_detector/overview.md) for derived values.

# Related

- [stack_detector](../stack_detector/overview.md)
- [issue_report](../issue_report/overview.md)
