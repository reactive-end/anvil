---
type: Code Module
title: test_files
description: "Which files and Rust functions are tests, and the no-test-tampering rule that refuses a change which skips tests or drops assertions."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T23:11:06.436Z"
sources:
  - id: test_files.rs
    resource: "../../../../crates/anvil-core/src/test_files.rs"
    title: crates/anvil-core/src/test_files.rs
  - id: test_tampering.rs
    resource: "../../../../crates/anvil-core/src/test_tampering.rs"
    title: crates/anvil-core/src/test_tampering.rs
    last_modified: "2026-11-30T02:19:03-04:00"
x-anvil-paths:
  - crates/anvil-core/src/test_files.rs
  - crates/anvil-core/src/test_tampering.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 503c4d35e36ebf78
---

# Purpose

The cheapest way to turn a red suite green is to weaken it. This module knows what a test is in every supported language, in one place, and judges what a change does to them.

# Responsibilities

- `test_files.rs`: `is_test_file` (any file of a suite, helpers included), `is_runnable_test_file` (one a runner can be pointed at), and the Rust attributes that make a function a test.
- `test_tampering.rs`: `check_test_tampering_diff` for test files, `check_inline_test_tampering` for the unit tests inside Rust sources (`#[cfg(test)]`), and `assertion_delta`, which the review packet shows.
- Not responsible for running tests: `anvil-graph` picks and runs them.

# Public interface

<!-- anvil:outline:start -->
- `function` `is_runnable_test_file` - `crates/anvil-core/src/test_files.rs:8`
- `function` `is_test_file` - `crates/anvil-core/src/test_files.rs:30`
- `function` `has_rust_tests` - `crates/anvil-core/src/test_files.rs:41`
- `function` `is_rust_test_attribute` - `crates/anvil-core/src/test_files.rs:47`
- `function` `check_test_tampering_diff` - `crates/anvil-core/src/test_tampering.rs:60`
- `function` `check_inline_test_tampering` - `crates/anvil-core/src/test_tampering.rs:108`
- `function` `assertion_delta` - `crates/anvil-core/src/test_tampering.rs:210`
<!-- anvil:outline:end -->

# Invariants

- Inline tests are judged over the whole change, so a test moved to another file is not a dropped one.
- In a Rust source, assertions count only inside a test module: production code asserts its own invariants.
- String literals are blanked first, so a fixture that quotes a skip marker is not taken for one.

# Dependencies

Unified diffs from [git](../git/overview.md).

# Related

- [review_gate](../review_gate/overview.md)
- [traits](../traits/overview.md)
