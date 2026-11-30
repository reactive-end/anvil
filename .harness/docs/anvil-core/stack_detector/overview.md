---
type: Code Module
title: stack_detector
description: "2 source files, 10 exported symbols."
status: draft
generated:
  by: anvil/0.10.0
  at: "2026-11-30T22:14:28.834Z"
x-anvil-paths:
  - crates/anvil-core/src/stack_detector/**
  - crates/anvil-core/src/stack_detector.rs
x-anvil-synced-commit: 832dbbd517c1
x-anvil-synced-digest: bc3ef70171adff51
---
# stack_detector

## Purpose

2 source files, 10 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `DetectedRepo` - `crates/anvil-core/src/stack_detector.rs:16`
- `class` `WorkspaceDetection` - `crates/anvil-core/src/stack_detector.rs:27`
- `method` `apply_to_config` - `crates/anvil-core/src/stack_detector.rs:34`
- `method` `merge_into_config` - `crates/anvil-core/src/stack_detector.rs:40`
- `function` `detect_workspace` - `crates/anvil-core/src/stack_detector.rs:193`
- `function` `detect_js_ts_stacks` - `crates/anvil-core/src/stack_detector/ecosystems.rs:11`
- `function` `detect_python_stack` - `crates/anvil-core/src/stack_detector/ecosystems.rs:83`
- `function` `detect_kotlin_android_stack` - `crates/anvil-core/src/stack_detector/ecosystems.rs:112`
- `function` `detect_php_laravel_stack` - `crates/anvil-core/src/stack_detector/ecosystems.rs:148`
- `function` `detect_flutter_rust_tools` - `crates/anvil-core/src/stack_detector/ecosystems.rs:197`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
