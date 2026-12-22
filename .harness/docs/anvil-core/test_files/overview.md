---
type: Code Module
title: test_files
description: "Which files and Rust functions are tests, and the no-test-tampering rule that refuses a change which skips tests or drops assertions."
status: draft
generated:
  by: anvil/0.14.7
  at: "2026-12-22T04:04:11.919Z"
sources:
  - id: test_files.rs
    resource: "../../../../crates/anvil-core/src/test_files.rs"
    title: crates/anvil-core/src/test_files.rs
    last_modified: "2026-12-21T19:22:56-04:00"
  - id: test_tampering.rs
    resource: "../../../../crates/anvil-core/src/test_tampering.rs"
    title: crates/anvil-core/src/test_tampering.rs
    last_modified: "2026-12-21T19:22:56-04:00"
  - id: test_history.rs
    resource: "../../../../crates/anvil-core/src/test_history.rs"
    title: crates/anvil-core/src/test_history.rs
x-anvil-paths:
  - crates/anvil-core/src/test_files.rs
  - crates/anvil-core/src/test_tampering.rs
  - crates/anvil-core/src/test_history.rs
x-anvil-synced-commit: a5c36a46dd1f
x-anvil-synced-digest: 8e6a07e94d72831e
---

# Purpose

The cheapest way to turn a red suite green is to weaken it. This module knows what a test is in every supported language, in one place, and judges what a change does to them.

# Responsibilities

- `test_files.rs`: `is_test_file` (any file of a suite, helpers included), `is_runnable_test_file` (one a runner can be pointed at), and the Rust attributes that make a function a test.
- `test_tampering.rs`: `check_test_tampering_diff` for test files, `check_inline_test_tampering` for the unit tests inside Rust sources (`#[cfg(test)]`), and `assertion_delta`, which the review packet shows.
- `test_history.rs`: how each test file did on which code (`.harness/.state/test_history.json`, local). A file that both passed and failed on the same code is unstable.
- Not responsible for running tests: `anvil-graph` picks and runs them.

# Public interface

<!-- anvil:outline:start -->
- `function` `is_runnable_test_file` - `crates/anvil-core/src/test_files.rs:8`
- `function` `is_test_file` - `crates/anvil-core/src/test_files.rs:30`
- `function` `has_rust_tests` - `crates/anvil-core/src/test_files.rs:41`
- `function` `is_rust_test_attribute` - `crates/anvil-core/src/test_files.rs:47`
- `class` `TestHistory` - `crates/anvil-core/src/test_history.rs:29`
- `method` `load` - `crates/anvil-core/src/test_history.rs:35`
- `method` `was_unstable_before` - `crates/anvil-core/src/test_history.rs:44`
- `method` `last_failure` - `crates/anvil-core/src/test_history.rs:52`
- `function` `record` - `crates/anvil-core/src/test_history.rs:81`
- `function` `check_test_files_tampering` - `crates/anvil-core/src/test_tampering.rs:62`
- `function` `check_test_tampering_diff` - `crates/anvil-core/src/test_tampering.rs:104`
- `function` `check_inline_test_tampering` - `crates/anvil-core/src/test_tampering.rs:156`
- `function` `assertion_delta` - `crates/anvil-core/src/test_tampering.rs:258`
<!-- anvil:outline:end -->

# Invariants

- Inline tests are judged over the whole change, so a test moved to another file is not a dropped one.
- In a Rust source, assertions count only inside a test module: production code asserts its own invariants.
- The history is no proof about the code being judged: only earlier code counts. A file enters it when it first fails.
- String literals are blanked first, so a fixture that quotes a skip marker is not taken for one.

# Dependencies

Unified diffs from [git](../git/overview.md).

# Related

- [review_gate](../review_gate/overview.md)
- [traits](../traits/overview.md)
