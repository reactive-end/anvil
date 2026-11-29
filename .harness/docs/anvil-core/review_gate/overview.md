---
type: Code Module
title: review_gate
description: "2 source files, 7 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:09.253Z"
x-anvil-paths:
  - crates/anvil-core/src/review_gate/**
  - crates/anvil-core/src/review_gate.rs
x-anvil-synced-commit: db88ea78dc1b
---
# review_gate

## Purpose

2 source files, 7 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `PacketRecord` - `crates/anvil-core/src/review_gate.rs:25`
- `class` `Approval` - `crates/anvil-core/src/review_gate.rs:33`
- `function` `fingerprint` - `crates/anvil-core/src/review_gate.rs:48`
- `function` `record_packet` - `crates/anvil-core/src/review_gate.rs:53`
- `function` `approve` - `crates/anvil-core/src/review_gate.rs:66`
- `function` `ensure_reviewed` - `crates/anvil-core/src/review_gate.rs:92`
- `function` `build_packet` - `crates/anvil-core/src/review_gate/packet.rs:27`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
