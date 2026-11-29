---
type: Code Module
title: search_cascade
description: "3 source files, 21 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:14.259Z"
x-anvil-paths:
  - crates/anvil-mcp/src/search_cascade/**
  - crates/anvil-mcp/src/search_cascade.rs
x-anvil-synced-commit: db88ea78dc1b
---
# search_cascade

## Purpose

3 source files, 21 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `constant` `DEFAULT_MAX_TOKENS` - `crates/anvil-mcp/src/search_cascade.rs:25`
- `constant` `GRAPH_LIMIT` - `crates/anvil-mcp/src/search_cascade.rs:27`
- `constant` `DOCS_LIMIT` - `crates/anvil-mcp/src/search_cascade.rs:29`
- `class` `CodeStage` - `crates/anvil-mcp/src/search_cascade.rs:40`
- `class` `CascadeOptions` - `crates/anvil-mcp/src/search_cascade.rs:52`
- `class` `Stage` - `crates/anvil-mcp/src/search_cascade.rs:74`
- `method` `as_str` - `crates/anvil-mcp/src/search_cascade.rs:82`
- `class` `Section` - `crates/anvil-mcp/src/search_cascade.rs:93`
- `class` `CodeSection` - `crates/anvil-mcp/src/search_cascade.rs:100`
- `class` `CascadeReport` - `crates/anvil-mcp/src/search_cascade.rs:108`
- `method` `found` - `crates/anvil-mcp/src/search_cascade.rs:122`
- `method` `nothing_to_search` - `crates/anvil-mcp/src/search_cascade.rs:127`
- `function` `cascade` - `crates/anvil-mcp/src/search_cascade.rs:133`
- `function` `cascade_with_graph` - `crates/anvil-mcp/src/search_cascade.rs:144`
- `class` `Literal` - `crates/anvil-mcp/src/search_cascade/literal.rs:11`
- `method` `parse` - `crates/anvil-mcp/src/search_cascade/literal.rs:20`
- `method` `is_literal` - `crates/anvil-mcp/src/search_cascade/literal.rs:36`
- `method` `looks_regex` - `crates/anvil-mcp/src/search_cascade/literal.rs:41`
- `function` `render` - `crates/anvil-mcp/src/search_cascade/render.rs:14`
- `function` `head_chars` - `crates/anvil-mcp/src/search_cascade/render.rs:43`
- `function` `next_step` - `crates/anvil-mcp/src/search_cascade/render.rs:49`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
