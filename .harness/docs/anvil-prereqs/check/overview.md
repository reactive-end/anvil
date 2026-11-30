---
type: Code Module
title: check
description: "6 source files, 12 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:14.973Z"
x-anvil-paths:
  - crates/anvil-prereqs/src/check/**
  - crates/anvil-prereqs/src/check.rs
x-anvil-synced-commit: db88ea78dc1b
---
# check

## Purpose

6 source files, 12 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `CheckOptions` - `crates/anvil-prereqs/src/check.rs:20`
- `class` `Ctx` - `crates/anvil-prereqs/src/check.rs:34`
- `method` `dir_of` - `crates/anvil-prereqs/src/check.rs:42`
- `function` `check` - `crates/anvil-prereqs/src/check.rs:51`
- `function` `failure_status` - `crates/anvil-prereqs/src/check.rs:73`
- `function` `check_custom` - `crates/anvil-prereqs/src/check/custom.rs:11`
- `function` `check_env_files` - `crates/anvil-prereqs/src/check/files.rs:11`
- `function` `check_env_vars` - `crates/anvil-prereqs/src/check/files.rs:39`
- `function` `check_paths` - `crates/anvil-prereqs/src/check/files.rs:59`
- `function` `check_mcp` - `crates/anvil-prereqs/src/check/mcp.rs:42`
- `function` `scan` - `crates/anvil-prereqs/src/check/secrets.rs:22`
- `function` `check_tools` - `crates/anvil-prereqs/src/check/tools.rs:15`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
