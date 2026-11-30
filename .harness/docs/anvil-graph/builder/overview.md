---
type: Code Module
title: builder
description: "4 source files, 15 exported symbols."
status: draft
generated:
  by: anvil/0.9.0
  at: "2026-11-30T16:16:26.438Z"
x-anvil-paths:
  - crates/anvil-graph/src/builder/**
  - crates/anvil-graph/src/builder.rs
x-anvil-synced-commit: a92014c694ec
x-anvil-synced-digest: da6c32115ae1c913
---
# builder

## Purpose

4 source files, 15 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `IncrementalStats` - `crates/anvil-graph/src/builder.rs:23`
- `function` `build_full` - `crates/anvil-graph/src/builder.rs:36`
- `function` `update_file` - `crates/anvil-graph/src/builder.rs:77`
- `function` `update_incremental` - `crates/anvil-graph/src/builder.rs:196`
- `function` `collect_source_files` - `crates/anvil-graph/src/builder/collect.rs:51`
- `function` `is_supported_source` - `crates/anvil-graph/src/builder/collect.rs:90`
- `function` `remove_file_incremental` - `crates/anvil-graph/src/builder/remove.rs:7`
- `function` `finalize_unused_slots` - `crates/anvil-graph/src/builder/remove.rs:61`
- `constant` `MAX_FILE_BYTES` - `crates/anvil-graph/src/builder/walker.rs:18`
- `class` `ExtractedFile` - `crates/anvil-graph/src/builder/walker.rs:20`
- `function` `file_stat_from_meta` - `crates/anvil-graph/src/builder/walker.rs:26`
- `function` `extract_one` - `crates/anvil-graph/src/builder/walker.rs:36`
- `function` `extract_from_bytes` - `crates/anvil-graph/src/builder/walker.rs:50`
- `function` `insert_file_facts` - `crates/anvil-graph/src/builder/walker.rs:66`
- `function` `push_resolved_edges` - `crates/anvil-graph/src/builder/walker.rs:159`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
