---
type: Code Module
title: fs_util
description: "Shared filesystem helpers: atomic writes, file locks, path relativization, JSONC stripping, and portable binary resolution."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:18.875Z"
sources:
  - id: fs_util
    resource: "../../../../crates/anvil-core/src/fs_util/"
    title: crates/anvil-core/src/fs_util/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: fs_util.rs
    resource: "../../../../crates/anvil-core/src/fs_util.rs"
    title: crates/anvil-core/src/fs_util.rs
    last_modified: "2026-11-30T02:19:14-04:00"
x-anvil-paths:
  - crates/anvil-core/src/fs_util/**
  - crates/anvil-core/src/fs_util.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Many components write state files concurrently and resolve tools on Windows and Unix; these helpers give them one correct implementation.

# Responsibilities

- `fs_util.rs`: atomic writes and locking.
- `path`: binary resolution across platforms, author slugs, and relative paths.
- `jsonc`: removes comments and trailing commas so JSONC files parse as JSON.

# Public interface

<!-- anvil:outline:start -->
- `module` `jsonc` - `crates/anvil-core/src/fs_util.rs:3`
- `module` `path` - `crates/anvil-core/src/fs_util.rs:4`
- `function` `atomic_write` - `crates/anvil-core/src/fs_util.rs:22`
- `constant` `STATE_LOCK_TIMEOUT_MS` - `crates/anvil-core/src/fs_util.rs:79`
- `function` `with_file_lock` - `crates/anvil-core/src/fs_util.rs:82`
- `function` `strip_jsonc` - `crates/anvil-core/src/fs_util/jsonc.rs:4`
- `function` `bin_in_path` - `crates/anvil-core/src/fs_util/path.rs:6`
- `function` `resolve_local_or_path_bin` - `crates/anvil-core/src/fs_util/path.rs:21`
- `function` `resolve_php_vendor_script` - `crates/anvil-core/src/fs_util/path.rs:35`
- `function` `resolve_php_bin` - `crates/anvil-core/src/fs_util/path.rs:45`
- `function` `resolve_godot_bin` - `crates/anvil-core/src/fs_util/path.rs:90`
- `function` `resolve_sonar_bin` - `crates/anvil-core/src/fs_util/path.rs:112`
- `function` `sanitize_author` - `crates/anvil-core/src/fs_util/path.rs:217`
- `function` `relativize_path` - `crates/anvil-core/src/fs_util/path.rs:238`
<!-- anvil:outline:end -->

# Invariants

- `with_file_lock` polls an OS advisory lock until its timeout. State that must not be lost
  (stats, circuit breaker, orchestrator and safe mode, active task, task ids, inbox, the hook's
  graph update) waits `STATE_LOCK_TIMEOUT_MS` (10 s); best-effort caches and per-turn hook state
  wait 0.5-2 s and skip their write.

# Dependencies

The standard library only.

# Related

- [stats](../stats/overview.md)
- [config](../config/overview.md)
