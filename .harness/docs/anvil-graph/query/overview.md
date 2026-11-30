---
type: Code Module
title: query
description: "6 source files, 21 exported symbols."
status: draft
generated:
  by: anvil/0.9.0
  at: "2026-11-30T16:16:26.057Z"
x-anvil-paths:
  - crates/anvil-graph/src/query/**
  - crates/anvil-graph/src/query.rs
x-anvil-synced-commit: a92014c694ec
x-anvil-synced-digest: 4667c88b3ee41ca6
---
# query

## Purpose

6 source files, 21 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `QueryHit` - `crates/anvil-graph/src/query.rs:22`
- `function` `query` - `crates/anvil-graph/src/query.rs:39`
- `function` `resolve_target_node` - `crates/anvil-graph/src/query.rs:174`
- `function` `symbol_kind_str` - `crates/anvil-graph/src/query.rs:286`
- `function` `enclosing_symbol` - `crates/anvil-graph/src/query/enclosing.rs:11`
- `function` `symbol_label` - `crates/anvil-graph/src/query/enclosing.rs:21`
- `function` `annotate_grep_report` - `crates/anvil-graph/src/query/enclosing.rs:38`
- `class` `OriginResult` - `crates/anvil-graph/src/query/origin.rs:13`
- `function` `find_origin` - `crates/anvil-graph/src/query/origin.rs:23`
- `class` `OutlineSymbol` - `crates/anvil-graph/src/query/outline.rs:14`
- `class` `FileOutline` - `crates/anvil-graph/src/query/outline.rs:25`
- `class` `RepoOutline` - `crates/anvil-graph/src/query/outline.rs:33`
- `function` `outline` - `crates/anvil-graph/src/query/outline.rs:41`
- `class` `SymbolSlice` - `crates/anvil-graph/src/query/symbol_read.rs:18`
- `function` `read_symbol` - `crates/anvil-graph/src/query/symbol_read.rs:31`
- `class` `PathStep` - `crates/anvil-graph/src/query/trace.rs:15`
- `class` `PathResult` - `crates/anvil-graph/src/query/trace.rs:24`
- `class` `NeighborEdge` - `crates/anvil-graph/src/query/trace.rs:32`
- `class` `ExplainResult` - `crates/anvil-graph/src/query/trace.rs:41`
- `function` `shortest_path` - `crates/anvil-graph/src/query/trace.rs:50`
- `function` `explain` - `crates/anvil-graph/src/query/trace.rs:113`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
