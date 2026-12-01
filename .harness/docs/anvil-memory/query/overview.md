---
type: Code Module
title: query
description: "Progressive-disclosure reads of persistent memory: BM25 FTS5 `search`, `timeline`, `get`, and the session context."
status: draft
generated:
  by: anvil/0.12.2
  at: "2026-12-01T22:13:34.084Z"
sources:
  - id: query
    resource: "../../../../crates/anvil-memory/src/query/"
    title: crates/anvil-memory/src/query/**
    last_modified: "2026-11-30T10:00:41-04:00"
  - id: query.rs
    resource: "../../../../crates/anvil-memory/src/query.rs"
    title: crates/anvil-memory/src/query.rs
    last_modified: "2026-12-01T16:51:17-04:00"
x-anvil-paths:
  - crates/anvil-memory/src/query/**
  - crates/anvil-memory/src/query.rs
x-anvil-synced-commit: 5f28a7628126
---

# Purpose

Agents should see short hits first and open full observations only when needed; this API returns them in that order (`mem_search` -> `mem_timeline` -> `mem_get`).

# Responsibilities

- `query.rs`: search, timeline, get, and session context.
- `map`: row mapping and the compact formatting of each disclosure level.

# Public interface

<!-- anvil:outline:start -->
- `function` `sanitize_fts_query` - `crates/anvil-memory/src/query.rs:23`
- `function` `search` - `crates/anvil-memory/src/query.rs:47`
- `function` `timeline` - `crates/anvil-memory/src/query.rs:78`
- `function` `get` - `crates/anvil-memory/src/query.rs:105`
- `function` `session_context` - `crates/anvil-memory/src/query.rs:122`
- `function` `linked_to_file` - `crates/anvil-memory/src/query.rs:164`
- `function` `linked_to_symbol` - `crates/anvil-memory/src/query.rs:186`
- `function` `collect_rows` - `crates/anvil-memory/src/query/map.rs:11`
- `function` `row_to_search_hit` - `crates/anvil-memory/src/query/map.rs:22`
- `function` `row_to_timeline_entry` - `crates/anvil-memory/src/query/map.rs:38`
- `function` `estimate_hit_tokens` - `crates/anvil-memory/src/query/map.rs:56`
<!-- anvil:outline:end -->

# Invariants

- Search results are summaries; the full observation is returned only by `get`.
- `linked_to_symbol` matches a quoted element of `related_symbols` exactly (no wildcard), newest first, sessions last, like `linked_to_file`.

# Dependencies

[store](../store/overview.md) and the memory model.

# Related

- [store](../store/overview.md)
- [scoped](../scoped/overview.md)
