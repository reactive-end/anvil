---
type: Code Module
title: store
description: "Persists the code graph as compact binary (`postcard` with a 24-byte stats header) and exports it as NetworkX node-link JSON."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:24.498Z"
sources:
  - id: store
    resource: "../../../../crates/anvil-graph/src/store/"
    title: crates/anvil-graph/src/store/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: store.rs
    resource: "../../../../crates/anvil-graph/src/store.rs"
    title: crates/anvil-graph/src/store.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-graph/src/store/**
  - crates/anvil-graph/src/store.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Loading the graph must be fast and the file small; a compact binary with suffix-compressed ids does both, and the JSON export serves external tools.

# Responsibilities

- `store.rs`: save and load with the stats header.
- `wire`: the `postcard` representation and node-id suffix compression.
- `export`: NetworkX node-link JSON.

# Public interface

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

# Invariants

- The stats header can be read without decoding the whole graph.

# Dependencies

[model](../model/overview.md) and `anvil-core`.

# Related

- [model](../model/overview.md)
- [builder](../builder/overview.md)
