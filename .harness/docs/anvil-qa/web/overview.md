---
type: Code Module
title: web
description: "2 source files, 11 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:16.643Z"
x-anvil-paths:
  - crates/anvil-qa/src/web/**
  - crates/anvil-qa/src/web.rs
x-anvil-synced-commit: db88ea78dc1b
---
# web

## Purpose

2 source files, 11 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `constant` `DOM_AUDIT_SCRIPT` - `crates/anvil-qa/src/web.rs:17`
- `constant` `DESKTOP_VIEWPORT` - `crates/anvil-qa/src/web.rs:20`
- `constant` `MOBILE_VIEWPORT` - `crates/anvil-qa/src/web.rs:23`
- `class` `WebEvalInput` - `crates/anvil-qa/src/web.rs:27`
- `class` `RawDomAudit` - `crates/anvil-qa/src/web.rs:38`
- `function` `evaluate_dom_audit` - `crates/anvil-qa/src/web.rs:60`
- `function` `build_cdp_evaluate_payload` - `crates/anvil-qa/src/web.rs:75`
- `function` `build_capture` - `crates/anvil-qa/src/web.rs:85`
- `function` `build_playwright_runner_script` - `crates/anvil-qa/src/web/playwright.rs:42`
- `function` `build_playwright_command` - `crates/anvil-qa/src/web/playwright.rs:100`
- `function` `run_playwright_capture` - `crates/anvil-qa/src/web/playwright.rs:108`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
