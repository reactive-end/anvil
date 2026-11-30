---
type: Code Module
title: query
description: "2 source files, 10 exported symbols."
status: draft
generated:
  by: anvil/0.8.1
  at: "2026-11-30T13:44:38.659Z"
x-anvil-paths:
  - crates/anvil-memory/src/query/**
  - crates/anvil-memory/src/query.rs
x-anvil-synced-commit: 520381a454c3
x-anvil-synced-digest: 8b8525a626a4b872
---
# query

## Purpose

2 source files, 10 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `function` `sanitize_fts_query` - `crates/anvil-memory/src/query.rs:23`
- `function` `search` - `crates/anvil-memory/src/query.rs:47`
- `function` `timeline` - `crates/anvil-memory/src/query.rs:78`
- `function` `get` - `crates/anvil-memory/src/query.rs:105`
- `function` `session_context` - `crates/anvil-memory/src/query.rs:122`
- `function` `linked_to_file` - `crates/anvil-memory/src/query.rs:164`
- `function` `collect_rows` - `crates/anvil-memory/src/query/map.rs:11`
- `function` `row_to_search_hit` - `crates/anvil-memory/src/query/map.rs:22`
- `function` `row_to_timeline_entry` - `crates/anvil-memory/src/query/map.rs:38`
- `function` `estimate_hit_tokens` - `crates/anvil-memory/src/query/map.rs:56`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
