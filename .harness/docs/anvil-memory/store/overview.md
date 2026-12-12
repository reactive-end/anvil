---
type: Code Module
title: store
description: "SQLite persistence of memory observations: `topic_key` upserts, TTL cleanup, and staleness updates."
status: draft
generated:
  by: anvil/0.13.2
  at: "2026-12-12T23:06:02.843Z"
sources:
  - id: store
    resource: "../../../../crates/anvil-memory/src/store/"
    title: crates/anvil-memory/src/store/**
    last_modified: "2026-12-12T18:55:10-04:00"
  - id: store.rs
    resource: "../../../../crates/anvil-memory/src/store.rs"
    title: crates/anvil-memory/src/store.rs
    last_modified: "2026-12-12T18:55:10-04:00"
x-anvil-paths:
  - crates/anvil-memory/src/store/**
  - crates/anvil-memory/src/store.rs
x-anvil-synced-commit: 19f42e6553a9
---

# Purpose

Memories must survive sessions, be searchable instantly, and stay current; one SQLite store with FTS5 does that locally, without a server.

# Responsibilities

- `store.rs`: writes, upserts by `topic_key`, expiry, and staleness.
- `sql`: row mapping and write helpers.
- Stores a memory's source quotes (`quotes`, a JSON column added by schema version 4); reading a memory checks them through `quotes` and reports it stale once a quoted text has left its file.
- `forget` leaves a tombstone (`tombstones`, `.harness/memory/tombstones.jsonl` next to the chunks) and every sync applies the tombstones, so a copy in another clone's chunks does not come back; a later save of the topic does.

# Public interface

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
- `method` `get_by_id` - `crates/anvil-memory/src/store.rs:151`
- `method` `get_by_topic_key` - `crates/anvil-memory/src/store.rs:156`
- `method` `list_with_relations` - `crates/anvil-memory/src/store.rs:171`
- `method` `update_freshness` - `crates/anvil-memory/src/store.rs:186`
- `method` `mark_files_changed` - `crates/anvil-memory/src/store.rs:200`
- `method` `delete_expired_sessions` - `crates/anvil-memory/src/store.rs:227`
- `method` `ingested_chunk_filenames` - `crates/anvil-memory/src/store.rs:236`
- `method` `ingested_chunk_hashes` - `crates/anvil-memory/src/store.rs:247`
- `method` `ingested_chunk_meta` - `crates/anvil-memory/src/store.rs:261`
- `method` `has_expired_observations` - `crates/anvil-memory/src/store.rs:283`
- `method` `record_ingested_chunk_in_tx` - `crates/anvil-memory/src/store.rs:291`
- `method` `record_ingested_chunk_meta_in_tx` - `crates/anvil-memory/src/store.rs:300`
- `constant` `OBS_COLUMNS` - `crates/anvil-memory/src/store/sql.rs:9`
- `function` `find_topic_meta_in_tx` - `crates/anvil-memory/src/store/sql.rs:13`
- `function` `insert_observation_row` - `crates/anvil-memory/src/store/sql.rs:23`
- `function` `update_observation_row` - `crates/anvil-memory/src/store/sql.rs:59`
- `function` `sync_observation_files` - `crates/anvil-memory/src/store/sql.rs:98`
- `function` `record_ingested_chunk_in_tx` - `crates/anvil-memory/src/store/sql.rs:115`
- `function` `delete_removed_chunk_in_tx` - `crates/anvil-memory/src/store/sql.rs:136`
- `function` `delete_expired_observations_in_tx` - `crates/anvil-memory/src/store/sql.rs:144`
- `function` `freshness_to_str` - `crates/anvil-memory/src/store/sql.rs:154`
- `function` `parse_freshness` - `crates/anvil-memory/src/store/sql.rs:162`
- `function` `row_to_observation` - `crates/anvil-memory/src/store/sql.rs:170`
<!-- anvil:outline:end -->

# Invariants

- Saving with an existing `topic_key` updates that observation instead of adding a duplicate.
- Expired observations are removed by the TTL cleanup.

# Dependencies

`rusqlite` (bundled, FTS5), the memory schema and model, and `anvil-core`.

# Related

- [query](../query/overview.md)
- [scoped](../scoped/overview.md)
