---
type: Code Module
title: stack_detector
description: "Detects the stacks and tools of a single repository or a monorepo from its manifests, and the root files each stack legitimately needs."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:20.747Z"
sources:
  - id: stack_detector
    resource: "../../../../crates/anvil-core/src/stack_detector/"
    title: crates/anvil-core/src/stack_detector/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: stack_detector.rs
    resource: "../../../../crates/anvil-core/src/stack_detector.rs"
    title: crates/anvil-core/src/stack_detector.rs
    last_modified: "2026-11-30T18:14:30-04:00"
x-anvil-paths:
  - crates/anvil-core/src/stack_detector/**
  - crates/anvil-core/src/stack_detector.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Anvil's defaults (checks, root hygiene, prerequisites) depend on the stack; detecting it from the files avoids asking the user and keeps the root allowlist right for Vite, Next, Angular, and others.

# Responsibilities

- Stack and tool detection per repository and per subrepo.
- `ecosystems`: manifest and tool probes per ecosystem.
- `stack_root_entries`: the root files a detected stack needs (for root hygiene).

# Public interface

<!-- anvil:outline:start -->
- `class` `DetectedRepo` - `crates/anvil-core/src/stack_detector.rs:16`
- `class` `WorkspaceDetection` - `crates/anvil-core/src/stack_detector.rs:27`
- `method` `apply_to_config` - `crates/anvil-core/src/stack_detector.rs:34`
- `method` `merge_into_config` - `crates/anvil-core/src/stack_detector.rs:40`
- `function` `stack_root_entries` - `crates/anvil-core/src/stack_detector.rs:164`
- `function` `detect_dir_stacks` - `crates/anvil-core/src/stack_detector.rs:178`
- `function` `detect_workspace` - `crates/anvil-core/src/stack_detector.rs:239`
- `function` `detect_js_ts_stacks` - `crates/anvil-core/src/stack_detector/ecosystems.rs:11`
- `function` `detect_python_stack` - `crates/anvil-core/src/stack_detector/ecosystems.rs:83`
- `function` `detect_kotlin_android_stack` - `crates/anvil-core/src/stack_detector/ecosystems.rs:112`
- `function` `detect_php_laravel_stack` - `crates/anvil-core/src/stack_detector/ecosystems.rs:148`
- `function` `detect_flutter_rust_tools` - `crates/anvil-core/src/stack_detector/ecosystems.rs:197`
<!-- anvil:outline:end -->

# Invariants

- Detection only reads files; it never runs project tools.

# Dependencies

[config](../config/overview.md) for the stack and tool kinds.

# Related

- [config](../config/overview.md)
- [rules](../../anvil-ast/rules/overview.md)
