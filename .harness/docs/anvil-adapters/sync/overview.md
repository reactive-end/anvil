---
type: Code Module
title: sync
description: "Non-destructive `anvil init` and `anvil sync`: managed blocks in agent docs, built-in skills, `.gitignore` entries, umbrella workspaces, and drift detection."
status: draft
generated:
  by: anvil/0.14.1
  at: "2026-12-15T03:31:51.972Z"
sources:
  - id: sync
    resource: "../../../../crates/anvil-adapters/src/sync/"
    title: crates/anvil-adapters/src/sync/**
    last_modified: "2026-12-14T10:45:28-04:00"
  - id: sync.rs
    resource: "../../../../crates/anvil-adapters/src/sync.rs"
    title: crates/anvil-adapters/src/sync.rs
    last_modified: "2026-12-14T10:45:28-04:00"
  - id: host.rs
    resource: "../../../../crates/anvil-adapters/src/host.rs"
    title: crates/anvil-adapters/src/host.rs
    last_modified: "2026-12-14T09:32:22-04:00"
x-anvil-paths:
  - crates/anvil-adapters/src/sync/**
  - crates/anvil-adapters/src/sync.rs
  - crates/anvil-adapters/src/host.rs
x-anvil-synced-commit: 0527e2e6a3fa
x-anvil-synced-digest: adf418c19d82ec1e
---

# Purpose

Agent instructions and skills ship inside the binary; `sync` writes them into each repository as thin adapters without touching what the user wrote around them, and reports when a repository is behind the build.

# Responsibilities

- Repository initialization and adapter synchronization.
- `managed`: the `anvil:managed` block in agent docs, `.gitignore` entries, and change-only writes.
- `local`: the files generated in each clone and kept out of git (built-in and `.harness/skills` copies in every adapter's skill folder, the orchestrator agents and `orchestrate` skill Anvil wrote, the task ledger `.harness/tasks/` and `tasks.json`). `sync` lists them in a managed `# anvil:local:start` ... `# anvil:local:end` block of `.gitignore` and runs `git rm --cached` on what the index still holds (files stay on disk); `restore_local_skills` writes the ones a clone lacks at session start, and `refresh_local_files` rewrites the block for commands that write generated files outside a sync (`anvil orchestrator setup`). The per-person `.claude/settings.local.json` is always listed once it exists. `share.skills` / `share.tasks` in `.harness/config.json` drop either group from the block.
- `drift`: read-only report of managed blocks and built-in skills that are missing or differ from this build (for `anvil doctor` and session start).
- `host` (crate root): what the machine says about Claude Code, for detection and `anvil doctor`.
- `umbrella`: discovers child repositories of an umbrella workspace and writes the root's agent docs.

# Public interface

<!-- anvil:outline:start -->
- `class` `HostSignals` - `crates/anvil-adapters/src/host.rs:19`
- `method` `detect` - `crates/anvil-adapters/src/host.rs:28`
- `method` `claude_code` - `crates/anvil-adapters/src/host.rs:39`
- `method` `claude_code_reason` - `crates/anvil-adapters/src/host.rs:44`
- `function` `claude_code_installed` - `crates/anvil-adapters/src/host.rs:54`
- `constant` `MANAGED_END` - `crates/anvil-adapters/src/sync.rs:30`
- `class` `SyncReport` - `crates/anvil-adapters/src/sync.rs:34`
- `function` `init_repo` - `crates/anvil-adapters/src/sync.rs:44`
- `function` `init_repo_with_adapter` - `crates/anvil-adapters/src/sync.rs:49`
- `function` `sync_repo` - `crates/anvil-adapters/src/sync.rs:62`
- `function` `sync_repo_with_adapter` - `crates/anvil-adapters/src/sync.rs:67`
- `function` `claude_unwired_warning` - `crates/anvil-adapters/src/sync.rs:123`
- `function` `infer_adapters_with_reason` - `crates/anvil-adapters/src/sync.rs:137`
- `function` `should_sync_cursor` - `crates/anvil-adapters/src/sync.rs:193`
- `function` `should_sync_windsurf` - `crates/anvil-adapters/src/sync.rs:197`
- `function` `should_sync_codex` - `crates/anvil-adapters/src/sync.rs:202`
- `function` `write_if_changed` - `crates/anvil-adapters/src/sync.rs:322`
- `function` `outdated_files` - `crates/anvil-adapters/src/sync/drift.rs:10`
- `function` `summarize_paths` - `crates/anvil-adapters/src/sync/drift.rs:38`
- `function` `local_paths` - `crates/anvil-adapters/src/sync/local.rs:22`
- `function` `refresh_local_files` - `crates/anvil-adapters/src/sync/local.rs:58`
- `function` `sync_local_files` - `crates/anvil-adapters/src/sync/local.rs:66`
- `function` `restore_local_skills` - `crates/anvil-adapters/src/sync/local.rs:91`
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
- The `anvil:local` block is replaced in place (one block, user lines around it kept) and removed when nothing is local. Untracking never deletes a file from disk, and only paths in the block are untracked. Session start writes only missing skill and agent files, and only once a sync has written the block, so it never rewrites a copy that exists or touches a repository that still shares them.
- Auto-detection runs only for a repository without a config; it never drops Claude Code when Claude Code is in use on the machine (`host::HostSignals`: `CLAUDECODE=1`, `~/.claude`, the `claude` CLI, or the IDE extension), so `.agents/` or `AGENTS.md` alone yields `all` there. The choice and its reason are returned in `SyncReport.notes`; a later sync inside Claude Code of a repository wired without it adds a `warning:` note instead of changing the config.

# Dependencies

`anvil-core` (config, filesystem helpers) and the embedded templates.

# Related

- [claude_code](../claude_code/overview.md)
- [antigravity](../antigravity/overview.md)
