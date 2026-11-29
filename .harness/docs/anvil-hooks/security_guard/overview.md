---
type: Code Module
title: security_guard
description: "4 source files, 11 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:13.546Z"
x-anvil-paths:
  - crates/anvil-hooks/src/security_guard/**
  - crates/anvil-hooks/src/security_guard.rs
x-anvil-synced-commit: db88ea78dc1b
---
# security_guard

## Purpose

4 source files, 11 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `Verdict` - `crates/anvil-hooks/src/security_guard.rs:19`
- `function` `check_security_guard` - `crates/anvil-hooks/src/security_guard.rs:44`
- `function` `evaluate` - `crates/anvil-hooks/src/security_guard.rs:59`
- `function` `tool_input_for` - `crates/anvil-hooks/src/security_guard.rs:99`
- `function` `bypasses_git_hooks` - `crates/anvil-hooks/src/security_guard.rs:111`
- `class` `TextKind` - `crates/anvil-hooks/src/security_guard/inputs.rs:59`
- `class` `GuardText` - `crates/anvil-hooks/src/security_guard/inputs.rs:68`
- `function` `is_mcp_tool` - `crates/anvil-hooks/src/security_guard/inputs.rs:74`
- `function` `guard_texts` - `crates/anvil-hooks/src/security_guard/inputs.rs:80`
- `function` `protects_config` - `crates/anvil-hooks/src/security_guard/inputs.rs:100`
- `function` `collect_strings` - `crates/anvil-hooks/src/security_guard/inputs.rs:192`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
