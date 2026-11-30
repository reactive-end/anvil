---
type: Code Module
title: store
description: "2 source files, 33 exported symbols."
status: draft
generated:
  by: anvil/0.8.1
  at: "2026-11-30T13:44:38.413Z"
x-anvil-paths:
  - crates/anvil-memory/src/store/**
  - crates/anvil-memory/src/store.rs
x-anvil-synced-commit: 520381a454c3
x-anvil-synced-digest: ccd757ae844e5b45
---
# store

## Purpose

2 source files, 33 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `sql` - `crates/anvil-memory/src/store.rs:3`
- `class` `IngestedChunkMeta` - `crates/anvil-memory/src/store.rs:22`
- `class` `MemoryStore` - `crates/anvil-memory/src/store.rs:29`
- `method` `open` - `crates/anvil-memory/src/store.rs:35`
- `method` `open_in_memory` - `crates/anvil-memory/src/store.rs:48`
- `method` `conn` - `crates/anvil-memory/src/store.rs:56`
- `method` `conn_mut` - `crates/anvil-memory/src/store.rs:61`
- `method` `upsert_observation` - `crates/anvil-memory/src/store.rs:66`
- `method` `upsert_in_tx` - `crates/anvil-memory/src/store.rs:79`
- `method` `upsert_in_tx_with_chunk` - `crates/anvil-memory/src/store.rs:87`
- `method` `get_by_id` - `crates/anvil-memory/src/store.rs:150`
- `method` `get_by_topic_key` - `crates/anvil-memory/src/store.rs:155`
- `method` `list_with_relations` - `crates/anvil-memory/src/store.rs:170`
- `method` `update_freshness` - `crates/anvil-memory/src/store.rs:185`
- `method` `mark_files_changed` - `crates/anvil-memory/src/store.rs:199`
- `method` `delete_expired_sessions` - `crates/anvil-memory/src/store.rs:226`
- `method` `ingested_chunk_filenames` - `crates/anvil-memory/src/store.rs:235`
- `method` `ingested_chunk_hashes` - `crates/anvil-memory/src/store.rs:246`
- `method` `ingested_chunk_meta` - `crates/anvil-memory/src/store.rs:260`
- `method` `has_expired_observations` - `crates/anvil-memory/src/store.rs:282`
- `method` `record_ingested_chunk_in_tx` - `crates/anvil-memory/src/store.rs:290`
- `method` `record_ingested_chunk_meta_in_tx` - `crates/anvil-memory/src/store.rs:299`
- `constant` `OBS_COLUMNS` - `crates/anvil-memory/src/store/sql.rs:9`
- `function` `find_topic_meta_in_tx` - `crates/anvil-memory/src/store/sql.rs:13`
- `function` `insert_observation_row` - `crates/anvil-memory/src/store/sql.rs:23`
- `function` `update_observation_row` - `crates/anvil-memory/src/store/sql.rs:57`
- `function` `sync_observation_files` - `crates/anvil-memory/src/store/sql.rs:94`
- `function` `record_ingested_chunk_in_tx` - `crates/anvil-memory/src/store/sql.rs:111`
- `function` `delete_removed_chunk_in_tx` - `crates/anvil-memory/src/store/sql.rs:132`
- `function` `delete_expired_observations_in_tx` - `crates/anvil-memory/src/store/sql.rs:140`
- `function` `freshness_to_str` - `crates/anvil-memory/src/store/sql.rs:150`
- `function` `parse_freshness` - `crates/anvil-memory/src/store/sql.rs:158`
- `function` `row_to_observation` - `crates/anvil-memory/src/store/sql.rs:166`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
