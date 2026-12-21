---
type: Code Module
title: review_gate
description: "Review gate of orchestrator mode: a task with changed files closes only after the orchestrator read a review packet of its current content and approved it."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:43.389Z"
sources:
  - id: review_gate
    resource: "../../../../crates/anvil-core/src/review_gate/"
    title: crates/anvil-core/src/review_gate/**
    last_modified: "2026-11-26T10:09:03-04:00"
  - id: review_gate.rs
    resource: "../../../../crates/anvil-core/src/review_gate.rs"
    title: crates/anvil-core/src/review_gate.rs
    last_modified: "2026-11-26T09:38:35-04:00"
x-anvil-paths:
  - crates/anvil-core/src/review_gate/**
  - crates/anvil-core/src/review_gate.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 043586ecec02f040
---

# Purpose

Executors write and the orchestrator judges; the gate makes the judgement mandatory and tied to exactly what was reviewed.

# Responsibilities

- `review_gate.rs`: approvals bound to a fingerprint of the task's files, and the check `task_done` runs.
- `packet`: a compact, deterministic digest of the change (files with line and assertion counts, the last check, a checklist, a capped diff).

# Public interface

<!-- anvil:outline:start -->
- `class` `PacketRecord` - `crates/anvil-core/src/review_gate.rs:25`
- `class` `Approval` - `crates/anvil-core/src/review_gate.rs:33`
- `function` `fingerprint` - `crates/anvil-core/src/review_gate.rs:48`
- `function` `record_packet` - `crates/anvil-core/src/review_gate.rs:53`
- `function` `approve` - `crates/anvil-core/src/review_gate.rs:66`
- `function` `ensure_reviewed` - `crates/anvil-core/src/review_gate.rs:92`
- `function` `build_packet` - `crates/anvil-core/src/review_gate/packet.rs:28`
<!-- anvil:outline:end -->

# Invariants

- Any edit after the review changes the fingerprint and invalidates the approval.
- Executors cannot approve.

# Dependencies

[git](../git/overview.md), [diff_grep](../diff_grep/overview.md), [orchestrator_mode](../orchestrator_mode/overview.md), `stats`, and `test_tampering`.

# Related

- [orchestrator_mode](../orchestrator_mode/overview.md)
- [git](../git/overview.md)
