---
type: Code Module
title: store
description: "3 source files, 11 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:12.847Z"
x-anvil-paths:
  - crates/anvil-graph/src/store/**
  - crates/anvil-graph/src/store.rs
x-anvil-synced-commit: db88ea78dc1b
---
# store

## Purpose

3 source files, 11 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `GraphHeader` - `crates/anvil-graph/src/store.rs:25`
- `function` `read_header` - `crates/anvil-graph/src/store.rs:33`
- `function` `default_bin_path` - `crates/anvil-graph/src/store.rs:43`
- `function` `default_json_path` - `crates/anvil-graph/src/store.rs:48`
- `function` `save_binary` - `crates/anvil-graph/src/store.rs:53`
- `function` `load_binary` - `crates/anvil-graph/src/store.rs:85`
- `function` `export_networkx_json` - `crates/anvil-graph/src/store/export.rs:52`
- `class` `GraphWire` - `crates/anvil-graph/src/store/wire.rs:10`
- `class` `WireNode` - `crates/anvil-graph/src/store/wire.rs:19`
- `function` `build_wire_nodes` - `crates/anvil-graph/src/store/wire.rs:33`
- `function` `unpack_wire_nodes` - `crates/anvil-graph/src/store/wire.rs:66`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
