---
type: Code Module
title: diff_classifier
description: "2 source files, 8 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:07.616Z"
x-anvil-paths:
  - crates/anvil-core/src/diff_classifier/**
  - crates/anvil-core/src/diff_classifier.rs
x-anvil-synced-commit: db88ea78dc1b
---
# diff_classifier

## Purpose

2 source files, 8 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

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

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
