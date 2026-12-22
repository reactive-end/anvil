---
okf_version: "0.3"
---

# Subdirectories

* [analytics](analytics/index.md) - Graph analytics for `anvil graph`: community detection, god nodes, import cycles, a Markdown report, and a self-contained HTML visualization.
* [builder](builder/index.md) - Builds the code graph of a whole repository in parallel and applies O(1) incremental updates when a file changes.
* [freshness](freshness/index.md) - Tells whether what a memory links to, its files and symbols, is still there and unchanged.
* [graphify_compat](graphify_compat/index.md) - Optional read-only overlay that ingests Graphify's semantic `concept` and `rationale` nodes and hyperedges from `graphify-out/graph.json`.
* [impact](impact/index.md) - Tier 1 of `anvil check`: reverse-BFS blast radius, targeted tests, filtered typechecks, architecture boundaries, and the unused-new-code guard.
* [model](model/index.md) - The code graph's data structures: interned `u32` node ids, compact edges, and the adjacency, file, symbol, and tombstone indexes.
* [query](query/index.md) - Graph queries for agents: BM25 symbol search, file outlines, symbol reads by AST span, enclosing-symbol lookup, shortest paths, explanations, and origin tracing.
* [resolvers](resolvers/index.md) - Turns the raw edges the extractors emit (imports, calls, inheritance, routes) into graph node ids, with one resolution strategy per language.
* [store](store/index.md) - Persists the code graph as compact binary (`postcard` with a 24-byte stats header) and exports it as NetworkX node-link JSON.
