---
type: Code Module
title: traits
description: "The types every crate shares: diagnostics, AST facts, tool results with why a tool did not run, and the traits that keep the crate graph acyclic."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:48.851Z"
sources:
  - id: traits.rs
    resource: "../../../../crates/anvil-core/src/traits.rs"
    title: crates/anvil-core/src/traits.rs
    last_modified: "2026-11-30T12:23:19-04:00"
x-anvil-paths:
  - crates/anvil-core/src/traits.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 5516a8c0f56a3a63
---

# Purpose

The parsers, the graph, the memory and the CLI pass the same facts around. Keeping those types and traits in `anvil-core` lets each crate depend on the core and not on each other.

# Responsibilities

- `Severity`, `Diagnostic`: what a rule reports.
- `Language`, `SymbolDef`, `EdgeRef`, `EdgeKind`, `FileAstFacts`, `LanguageExtractor`: what one parse of a file yields.
- `CompressedOutput`, `SkipReason`, `OutputParser`: the result of a build, test or lint command.
- `SymbolFreshnessProvider`: how `anvil-memory` asks the graph whether a memory is still true, without depending on it.
- `Tier`, `DiffCategory`: what a change needs to be verified.
- Not responsible for behaviour: each trait is implemented in the crate that owns the work.

# Public interface

<!-- anvil:outline:start -->
- `class` `Severity` - `crates/anvil-core/src/traits.rs:11`
- `class` `Diagnostic` - `crates/anvil-core/src/traits.rs:19`
- `class` `Language` - `crates/anvil-core/src/traits.rs:36`
- `class` `SymbolKind` - `crates/anvil-core/src/traits.rs:64`
- `class` `SymbolDef` - `crates/anvil-core/src/traits.rs:79`
- `class` `EdgeKind` - `crates/anvil-core/src/traits.rs:94`
- `class` `EdgeRef` - `crates/anvil-core/src/traits.rs:110`
- `class` `FileAstFacts` - `crates/anvil-core/src/traits.rs:120`
- `interface` `LanguageExtractor` - `crates/anvil-core/src/traits.rs:130`
- `method` `language` - `crates/anvil-core/src/traits.rs:131`
- `method` `extract` - `crates/anvil-core/src/traits.rs:132`
- `class` `FreshnessState` - `crates/anvil-core/src/traits.rs:138`
- `class` `FreshnessReport` - `crates/anvil-core/src/traits.rs:146`
- `interface` `SymbolFreshnessProvider` - `crates/anvil-core/src/traits.rs:152`
- `method` `check_freshness` - `crates/anvil-core/src/traits.rs:153`
- `class` `Tier` - `crates/anvil-core/src/traits.rs:163`
- `class` `DiffCategory` - `crates/anvil-core/src/traits.rs:172`
- `class` `CompressedOutput` - `crates/anvil-core/src/traits.rs:184`
- `class` `SkipReason` - `crates/anvil-core/src/traits.rs:201`
- `method` `pass` - `crates/anvil-core/src/traits.rs:210`
- `method` `skipped` - `crates/anvil-core/src/traits.rs:225`
- `interface` `OutputParser` - `crates/anvil-core/src/traits.rs:231`
- `method` `name` - `crates/anvil-core/src/traits.rs:232`
- `method` `matches` - `crates/anvil-core/src/traits.rs:233`
- `method` `parse` - `crates/anvil-core/src/traits.rs:234`
<!-- anvil:outline:end -->

# Invariants

- `CompressedOutput::skip` says why a tool did not run. `ToolMissing` (the project uses it, this machine lacks it) leaves the change unverified and is never a pass; `NotConfigured` owes nothing.
- A tool that ran leaves `skip` empty, whether it passed or failed.

# Dependencies

`serde` for the types that reach disk or the MCP answers.

# Related

- [compressor](../compressor/overview.md)
- [test_files](../test_files/overview.md)
