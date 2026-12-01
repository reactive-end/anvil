---
type: Code Module
title: web
description: "Web QA: evaluates `dom_audit.js` results and console errors into a compressed report, and builds the Playwright or CDP commands that capture them."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:29.421Z"
sources:
  - id: web
    resource: "../../../../crates/anvil-qa/src/web/"
    title: crates/anvil-qa/src/web/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: web.rs
    resource: "../../../../crates/anvil-qa/src/web.rs"
    title: crates/anvil-qa/src/web.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-qa/src/web/**
  - crates/anvil-qa/src/web.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

A rendered page can break in ways no unit test sees; the audit captures them and this module turns them into a short report.

# Responsibilities

- `web.rs`: DOM assertion evaluation and capture ingestion.
- `playwright`: generation and optional execution of the headless runner script.

# Public interface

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

# Invariants

- The audit script is the one embedded in the binary, so every run uses the same checks.

# Dependencies

[scripts](../scripts/overview.md) and the QA model.

# Related

- [scripts](../scripts/overview.md)
- [flows](../flows/overview.md)
