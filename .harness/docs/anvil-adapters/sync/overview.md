---
type: Code Module
title: sync
description: "Non-destructive `anvil init` and `anvil sync`: managed blocks in agent docs, built-in skills, `.gitignore` entries, umbrella workspaces, and drift detection."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:14.604Z"
sources:
  - id: sync
    resource: "../../../../crates/anvil-adapters/src/sync/"
    title: crates/anvil-adapters/src/sync/**
    last_modified: "2026-11-29T17:52:36-04:00"
  - id: sync.rs
    resource: "../../../../crates/anvil-adapters/src/sync.rs"
    title: crates/anvil-adapters/src/sync.rs
    last_modified: "2026-11-29T17:52:36-04:00"
x-anvil-paths:
  - crates/anvil-adapters/src/sync/**
  - crates/anvil-adapters/src/sync.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Agent instructions and skills ship inside the binary; `sync` writes them into each repository as thin adapters without touching what the user wrote around them, and reports when a repository is behind the build.

# Responsibilities

- Repository initialization and adapter synchronization.
- `managed`: the `anvil:managed` block in agent docs, `.gitignore` entries, and change-only writes.
- `drift`: read-only report of managed blocks and built-in skills that are missing or differ from this build (for `anvil doctor` and session start).
- `umbrella`: discovers child repositories of an umbrella workspace and writes the root's agent docs.

# Public interface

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

# Invariants

- Text outside the managed block, and user skills with their own names, are never rewritten.
- Files are written only when their content changes.

# Dependencies

`anvil-core` (config, filesystem helpers) and the embedded templates.

# Related

- [claude_code](../claude_code/overview.md)
- [antigravity](../antigravity/overview.md)
