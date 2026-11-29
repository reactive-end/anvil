---
type: Code Module
title: lockfile
description: "2 source files, 11 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:10.466Z"
x-anvil-paths:
  - crates/anvil-deps/src/lockfile/**
  - crates/anvil-deps/src/lockfile.rs
x-anvil-synced-commit: db88ea78dc1b
---
# lockfile

## Purpose

2 source files, 11 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `function` `resolve_specs` - `crates/anvil-deps/src/lockfile.rs:116`
- `typealias` `LockedVersions` - `crates/anvil-deps/src/lockfile/formats.rs:8`
- `function` `parse_cargo_lock` - `crates/anvil-deps/src/lockfile/formats.rs:23`
- `function` `parse_python_lock` - `crates/anvil-deps/src/lockfile/formats.rs:43`
- `function` `normalize_pypi_name` - `crates/anvil-deps/src/lockfile/formats.rs:60`
- `function` `parse_composer_lock` - `crates/anvil-deps/src/lockfile/formats.rs:75`
- `function` `parse_npm_lock` - `crates/anvil-deps/src/lockfile/formats.rs:97`
- `function` `parse_yarn_lock` - `crates/anvil-deps/src/lockfile/formats.rs:141`
- `function` `parse_pnpm_lock` - `crates/anvil-deps/src/lockfile/formats.rs:173`
- `function` `parse_pubspec_lock` - `crates/anvil-deps/src/lockfile/formats.rs:197`
- `function` `parse_gradle_lockfile` - `crates/anvil-deps/src/lockfile/formats.rs:229`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
