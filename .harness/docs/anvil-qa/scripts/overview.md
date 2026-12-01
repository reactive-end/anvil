---
type: Code Module
title: scripts
description: "Browser-side JavaScript embedded in the binary: `dom_audit.js` audits a rendered page and `flow_runner.js` runs one flow with Playwright."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:29.148Z"
sources:
  - id: scripts
    resource: "../../../../crates/anvil-qa/scripts/"
    title: crates/anvil-qa/scripts/**
    last_modified: "2026-11-27T17:43:04-04:00"
x-anvil-paths:
  - crates/anvil-qa/scripts/**
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Some QA work must run inside the browser or Node; these scripts do that and report JSON that the Rust side judges.

# Responsibilities

- `dom_audit.js`: reports page errors, horizontal overflow, clipped text, overlapping interactive elements, zero-size controls, and broken images.
- `flow_runner.js`: loads Playwright from the project, executes the plan the Rust side fills in (`__ANVIL_FLOW_PLAN__`), and prints what the browser observed.

# Public interface

<!-- anvil:outline:start -->
_No exported symbols found._
<!-- anvil:outline:end -->

# Invariants

- The scripts report observations only; judging them against expectations stays in Rust.

# Dependencies

Embedded by [web](../web/overview.md) (`DOM_AUDIT_SCRIPT`) and [flows](../flows/overview.md) (`FLOW_RUNNER_SCRIPT`); Playwright for the flow runner.

# Related

- [web](../web/overview.md)
- [flows](../flows/overview.md)
