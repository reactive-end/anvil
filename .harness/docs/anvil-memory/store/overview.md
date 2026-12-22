---
type: Code Module
title: store
description: "SQLite persistence of memory observations: `topic_key` upserts, TTL cleanup, and staleness updates."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:16.615Z"
sources:
  - id: store
    resource: "../../../../crates/anvil-memory/src/store/"
    title: crates/anvil-memory/src/store/**
    last_modified: "2026-12-12T18:55:10-04:00"
  - id: store.rs
    resource: "../../../../crates/anvil-memory/src/store.rs"
    title: crates/anvil-memory/src/store.rs
    last_modified: "2026-12-12T18:55:10-04:00"
  - id: staleness.rs
    resource: "../../../../crates/anvil-memory/src/staleness.rs"
    title: crates/anvil-memory/src/staleness.rs
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: review.rs
    resource: "../../../../crates/anvil-memory/src/review.rs"
    title: crates/anvil-memory/src/review.rs
x-anvil-paths:
  - crates/anvil-memory/src/store/**
  - crates/anvil-memory/src/store.rs
  - crates/anvil-memory/src/staleness.rs
  - crates/anvil-memory/src/review.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: bf9693b71eb611ba
---

# Purpose

Memories must survive sessions, be searchable instantly, and stay current; one SQLite store with FTS5 does that locally, without a server.

# Responsibilities

- `store.rs`: writes, upserts by `topic_key`, expiry, and staleness.
- `sql`: row mapping and write helpers.
- `staleness`: compares the linked files and symbols with what a `SymbolFreshnessProvider` knows.
- `review`: the records worth another look: evidence that is gone, linked files committed to since (the
  commit that came with the record does not count), pairs with much the same words, and records linked to
  nothing. It only lists.
- Stores a memory's source quotes (`quotes`, a JSON column added by schema version 4); reading a memory checks them through `quotes` and reports it stale once a quoted text has left its file.
- `forget` leaves a tombstone (`tombstones`, `.harness/memory/tombstones.jsonl` next to the chunks) and every sync applies the tombstones, so a copy in another clone's chunks does not come back; a later save of the topic does.

# Public interface

<!-- anvil:outline:start -->
- `class` `Commits` - `crates/anvil-memory/src/review.rs:20`
- `class` `LeftBehind` - `crates/anvil-memory/src/review.rs:29`
- `class` `Repeated` - `crates/anvil-memory/src/review.rs:39`
- `class` `Review` - `crates/anvil-memory/src/review.rs:47`
- `function` `review` - `crates/anvil-memory/src/review.rs:59`
- `function` `evaluate_staleness` - `crates/anvil-memory/src/staleness.rs:13`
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
- `method` `list_all` - `crates/anvil-memory/src/store.rs:176`
- `method` `update_freshness` - `crates/anvil-memory/src/store.rs:192`
- `method` `mark_files_changed` - `crates/anvil-memory/src/store.rs:206`
- `method` `delete_expired_sessions` - `crates/anvil-memory/src/store.rs:233`
- `method` `ingested_chunk_filenames` - `crates/anvil-memory/src/store.rs:242`
- `method` `ingested_chunk_hashes` - `crates/anvil-memory/src/store.rs:253`
- `method` `ingested_chunk_meta` - `crates/anvil-memory/src/store.rs:267`
- `method` `has_expired_observations` - `crates/anvil-memory/src/store.rs:289`
- `method` `record_ingested_chunk_in_tx` - `crates/anvil-memory/src/store.rs:297`
- `method` `record_ingested_chunk_meta_in_tx` - `crates/anvil-memory/src/store.rs:306`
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
- A record that waits for verification stays so until it is saved again: the graph catching up with an edit
  does not mean that anybody read the record.

# Dependencies

`rusqlite` (bundled, FTS5), the memory schema and model, and `anvil-core`.

# Related

- [query](../query/overview.md)
- [scoped](../scoped/overview.md)
