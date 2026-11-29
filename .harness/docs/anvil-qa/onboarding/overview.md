---
type: Code Module
title: onboarding
description: "2 source files, 12 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:16.170Z"
x-anvil-paths:
  - crates/anvil-qa/src/onboarding/**
  - crates/anvil-qa/src/onboarding.rs
x-anvil-synced-commit: db88ea78dc1b
---
# onboarding

## Purpose

2 source files, 12 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `class` `ToolAvailability` - `crates/anvil-qa/src/onboarding.rs:15`
- `method` `probe` - `crates/anvil-qa/src/onboarding.rs:25`
- `function` `detect_ui_platform` - `crates/anvil-qa/src/onboarding.rs:31`
- `function` `build_onboarding_prompt` - `crates/anvil-qa/src/onboarding.rs:66`
- `function` `build_onboarding_prompt_with` - `crates/anvil-qa/src/onboarding.rs:72`
- `function` `persist_web_driver` - `crates/anvil-qa/src/onboarding.rs:93`
- `function` `persist_mobile_driver` - `crates/anvil-qa/src/onboarding.rs:101`
- `function` `parse_web_driver` - `crates/anvil-qa/src/onboarding.rs:109`
- `function` `parse_mobile_driver` - `crates/anvil-qa/src/onboarding.rs:120`
- `function` `probe_tools` - `crates/anvil-qa/src/onboarding/options.rs:12`
- `function` `build_web_options` - `crates/anvil-qa/src/onboarding/options.rs:29`
- `function` `build_mobile_options` - `crates/anvil-qa/src/onboarding/options.rs:64`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
