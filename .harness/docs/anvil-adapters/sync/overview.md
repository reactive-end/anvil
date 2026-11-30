---
type: Code Module
title: sync
description: "4 source files, 24 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:05.034Z"
x-anvil-paths:
  - crates/anvil-adapters/src/sync/**
  - crates/anvil-adapters/src/sync.rs
x-anvil-synced-commit: db88ea78dc1b
---
# sync

## Purpose

4 source files, 24 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `constant` `MANAGED_END` - `crates/anvil-adapters/src/sync.rs:27`
- `class` `SyncReport` - `crates/anvil-adapters/src/sync.rs:31`
- `function` `init_repo` - `crates/anvil-adapters/src/sync.rs:38`
- `function` `init_repo_with_adapter` - `crates/anvil-adapters/src/sync.rs:43`
- `function` `sync_repo` - `crates/anvil-adapters/src/sync.rs:56`
- `function` `sync_repo_with_adapter` - `crates/anvil-adapters/src/sync.rs:61`
- `function` `should_sync_cursor` - `crates/anvil-adapters/src/sync.rs:141`
- `function` `should_sync_windsurf` - `crates/anvil-adapters/src/sync.rs:145`
- `function` `should_sync_codex` - `crates/anvil-adapters/src/sync.rs:150`
- `function` `write_if_changed` - `crates/anvil-adapters/src/sync.rs:264`
- `function` `outdated_files` - `crates/anvil-adapters/src/sync/drift.rs:10`
- `function` `summarize_paths` - `crates/anvil-adapters/src/sync/drift.rs:38`
- `function` `sync_gitignore` - `crates/anvil-adapters/src/sync/managed.rs:5`
- `function` `read_optional_string` - `crates/anvil-adapters/src/sync/managed.rs:39`
- `function` `sync_managed_file` - `crates/anvil-adapters/src/sync/managed.rs:46`
- `function` `sync_managed_doc` - `crates/anvil-adapters/src/sync/managed.rs:53`
- `function` `merge_managed_markdown` - `crates/anvil-adapters/src/sync/managed.rs:63`
- `class` `UmbrellaSubrepo` - `crates/anvil-adapters/src/sync/umbrella.rs:7`
- `function` `init_umbrella_root` - `crates/anvil-adapters/src/sync/umbrella.rs:15`
- `function` `sync_umbrella_secondary_ides` - `crates/anvil-adapters/src/sync/umbrella.rs:59`
- `function` `discover_umbrella_subrepos` - `crates/anvil-adapters/src/sync/umbrella.rs:103`
- `function` `collect_umbrella_depth` - `crates/anvil-adapters/src/sync/umbrella.rs:110`
- `function` `sanitize_subrepo_slug` - `crates/anvil-adapters/src/sync/umbrella.rs:147`
- `function` `render_umbrella_doc` - `crates/anvil-adapters/src/sync/umbrella.rs:157`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
