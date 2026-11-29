---
type: Code Module
title: audit
description: "2 source files, 9 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:10.236Z"
x-anvil-paths:
  - crates/anvil-deps/src/audit/**
  - crates/anvil-deps/src/audit.rs
x-anvil-synced-commit: db88ea78dc1b
---
# audit

## Purpose

2 source files, 9 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `LiveRegistryFetcher` - `crates/anvil-deps/src/audit.rs:34`
- `class` `AuditOptions` - `crates/anvil-deps/src/audit.rs:70`
- `method` `from_repo` - `crates/anvil-deps/src/audit.rs:91`
- `function` `is_supported_manifest` - `crates/anvil-deps/src/audit.rs:108`
- `function` `parse_manifest` - `crates/anvil-deps/src/audit.rs:125`
- `function` `audit_changed_files` - `crates/anvil-deps/src/audit.rs:147`
- `function` `audit_manifests` - `crates/anvil-deps/src/audit.rs:159`
- `function` `fetch_misses_bounded` - `crates/anvil-deps/src/audit/worker.rs:16`
- `function` `evaluate_health` - `crates/anvil-deps/src/audit/worker.rs:96`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
