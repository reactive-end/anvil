---
okf_version: "0.3"
---

# Subdirectories

* [integrity](integrity/index.md) - Source quotes that mark a memory stale once its code changes, and tombstones that keep a forgotten memory from coming back.
* [query](query/index.md) - Progressive-disclosure reads of persistent memory: BM25 FTS5 `search`, `timeline`, `get`, and the session context.
* [redactor](redactor/index.md) - Overview of the `redactor` module.
* [scoped](scoped/index.md) - The user's global memory: machine-wide facts shared by every repository, merged into every read.
* [store](store/index.md) - SQLite persistence of memory observations: `topic_key` upserts, TTL cleanup, and staleness updates.
