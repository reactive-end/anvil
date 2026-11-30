---
type: Code Module
title: orchestrator_mode
description: "2 source files, 11 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:31:43.867Z"
x-anvil-paths:
  - crates/anvil-core/src/orchestrator_mode/**
  - crates/anvil-core/src/orchestrator_mode.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: 8472ec7b2b142efb
---
# orchestrator_mode

## Purpose

2 source files, 11 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `Announcement` - `crates/anvil-core/src/orchestrator_mode.rs:52`
- `function` `is_enabled` - `crates/anvil-core/src/orchestrator_mode.rs:60`
- `function` `next_announcement` - `crates/anvil-core/src/orchestrator_mode.rs:66`
- `function` `set_enabled` - `crates/anvil-core/src/orchestrator_mode.rs:80`
- `function` `record_spawn` - `crates/anvil-core/src/orchestrator_mode.rs:89`
- `function` `recent_spawns` - `crates/anvil-core/src/orchestrator_mode.rs:103`
- `function` `parse_scope` - `crates/anvil-core/src/orchestrator_mode.rs:116`
- `function` `grant_scope` - `crates/anvil-core/src/orchestrator_mode.rs:140`
- `function` `granted_scope` - `crates/anvil-core/src/orchestrator_mode.rs:156`
- `function` `scope_allows` - `crates/anvil-core/src/orchestrator_mode.rs:167`
- `function` `overlapping_entry` - `crates/anvil-core/src/orchestrator_mode/overlap.rs:9`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
