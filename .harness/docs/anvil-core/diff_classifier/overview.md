---
type: Code Module
title: diff_classifier
description: "Classifies the changed files and hunks of a diff (docs, style, config, logic, contracts, UI, deps) to pick the verification tier `anvil check` runs."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:17.933Z"
sources:
  - id: diff_classifier
    resource: "../../../../crates/anvil-core/src/diff_classifier/"
    title: crates/anvil-core/src/diff_classifier/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: diff_classifier.rs
    resource: "../../../../crates/anvil-core/src/diff_classifier.rs"
    title: crates/anvil-core/src/diff_classifier.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-core/src/diff_classifier/**
  - crates/anvil-core/src/diff_classifier.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Not every change needs a typecheck and tests; classifying the diff first lets `anvil check` skip work a docs or style change cannot break.

# Responsibilities

- Maps each changed file and hunk to a category and the categories to a tier.
- `style`: recognizes style-only hunks in JSX, TSX, HTML, and CSS.

# Public interface

<!-- anvil:outline:start -->
- `class` `ChangedFile` - `crates/anvil-core/src/diff_classifier.rs:12`
- `method` `from_path` - `crates/anvil-core/src/diff_classifier.rs:18`
- `method` `with_hunks` - `crates/anvil-core/src/diff_classifier.rs:22`
- `class` `FileClassification` - `crates/anvil-core/src/diff_classifier.rs:29`
- `class` `DiffClassification` - `crates/anvil-core/src/diff_classifier.rs:37`
- `function` `classify_paths` - `crates/anvil-core/src/diff_classifier.rs:48`
- `function` `classify_files` - `crates/anvil-core/src/diff_classifier.rs:54`
- `function` `hunks_are_style_only` - `crates/anvil-core/src/diff_classifier/style.rs:8`
<!-- anvil:outline:end -->

# Invariants

- When a change mixes categories, the strictest one decides the tier.

# Dependencies

The shared traits of `anvil-core`.

# Related

- [duplication](../duplication/overview.md)
- [git](../git/overview.md)
