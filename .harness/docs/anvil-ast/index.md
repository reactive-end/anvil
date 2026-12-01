---
okf_version: "0.3"
---

# Subdirectories

* [extractors](extractors/index.md) - Single-pass tree-sitter extractors that record each file's symbols and raw edges (imports, calls, inheritance, HTTP routes, template renders) for the code graph.
* [godot](godot/index.md) - Pure-Rust analyzer for Godot 4 files (`.gd`, `.tscn`, `.tres`, `.gdshader`): symbols, edges, and the Tier 0 Godot rules without a tree-sitter grammar.
* [rules](rules/index.md) - Tier 0 AST rules run on each changed file: escape hatches, deferred-work markers, narrative comments, swallowed errors, debug leftovers, commented-out code, `any`, barrels, and root hygiene.
