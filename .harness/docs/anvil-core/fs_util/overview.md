---
type: Code Module
title: fs_util
description: "3 source files, 13 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:08.316Z"
x-anvil-paths:
  - crates/anvil-core/src/fs_util/**
  - crates/anvil-core/src/fs_util.rs
x-anvil-synced-commit: db88ea78dc1b
---
# fs_util

## Purpose

3 source files, 13 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `jsonc` - `crates/anvil-core/src/fs_util.rs:3`
- `module` `path` - `crates/anvil-core/src/fs_util.rs:4`
- `function` `atomic_write` - `crates/anvil-core/src/fs_util.rs:22`
- `function` `with_file_lock` - `crates/anvil-core/src/fs_util.rs:76`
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

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
