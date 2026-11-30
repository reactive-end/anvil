---
type: Code Module
title: model
description: "4 source files, 33 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:12.142Z"
x-anvil-paths:
  - crates/anvil-graph/src/model/**
  - crates/anvil-graph/src/model.rs
x-anvil-synced-commit: db88ea78dc1b
---
# model

## Purpose

4 source files, 33 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `CodeGraph` - `crates/anvil-graph/src/model.rs:16`
- `method` `new` - `crates/anvil-graph/src/model.rs:52`
- `method` `file_node_id` - `crates/anvil-graph/src/model.rs:57`
- `method` `symbol_node_id` - `crates/anvil-graph/src/model.rs:62`
- `method` `semantic_node_id` - `crates/anvil-graph/src/model.rs:67`
- `method` `normalize_rel_path` - `crates/anvil-graph/src/model.rs:72`
- `method` `node_by_id` - `crates/anvil-graph/src/model.rs:78`
- `method` `get_node` - `crates/anvil-graph/src/model.rs:108`
- `method` `contains_node_id` - `crates/anvil-graph/src/model.rs:113`
- `method` `intern_external` - `crates/anvil-graph/src/model.rs:118`
- `method` `external_str` - `crates/anvil-graph/src/model.rs:135`
- `method` `edge_target_label` - `crates/anvil-graph/src/model.rs:144`
- `method` `outgoing_edges` - `crates/anvil-graph/src/model.rs:153`
- `method` `incoming_edges` - `crates/anvil-graph/src/model.rs:165`
- `method` `compact_tombstones` - `crates/anvil-graph/src/model/indexes.rs:8`
- `method` `rebuild_indexes` - `crates/anvil-graph/src/model/indexes.rs:53`
- `method` `rebuild_adjacency` - `crates/anvil-graph/src/model/indexes.rs:113`
- `method` `insert_symbol_node` - `crates/anvil-graph/src/model/indexes.rs:175`
- `method` `insert_node_with_slot` - `crates/anvil-graph/src/model/indexes.rs:189`
- `method` `push_edge` - `crates/anvil-graph/src/model/indexes.rs:214`
- `function` `serialize` - `crates/anvil-graph/src/model/serde_fxmap.rs:9`
- `function` `deserialize` - `crates/anvil-graph/src/model/serde_fxmap.rs:21`
- `typealias` `NodeId` - `crates/anvil-graph/src/model/types.rs:7`
- `constant` `INVALID_NODE_ID` - `crates/anvil-graph/src/model/types.rs:10`
- `constant` `EXTERNAL_TARGET_FLAG` - `crates/anvil-graph/src/model/types.rs:13`
- `class` `NodeKind` - `crates/anvil-graph/src/model/types.rs:18`
- `class` `GraphEdgeKind` - `crates/anvil-graph/src/model/types.rs:27`
- `class` `GraphNode` - `crates/anvil-graph/src/model/types.rs:63`
- `method` `is_tombstone` - `crates/anvil-graph/src/model/types.rs:79`
- `class` `CompactEdge` - `crates/anvil-graph/src/model/types.rs:86`
- `method` `is_tombstone` - `crates/anvil-graph/src/model/types.rs:95`
- `method` `is_resolved` - `crates/anvil-graph/src/model/types.rs:100`
- `method` `external_index` - `crates/anvil-graph/src/model/types.rs:107`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
