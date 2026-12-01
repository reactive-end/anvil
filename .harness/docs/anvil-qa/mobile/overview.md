---
type: Code Module
title: mobile
description: "Android QA scans: a fast linear scan of `uiautomator` XML, an `adb logcat` scan for crashes and ANRs, and Roborazzi screenshot-diff detection."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:28.550Z"
sources:
  - id: mobile
    resource: "../../../../crates/anvil-qa/src/mobile/"
    title: crates/anvil-qa/src/mobile/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: mobile.rs
    resource: "../../../../crates/anvil-qa/src/mobile.rs"
    title: crates/anvil-qa/src/mobile.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-qa/src/mobile/**
  - crates/anvil-qa/src/mobile.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Mobile changes break at run time; these scans read what the device and the screenshot tests already produce, without a full UI test framework.

# Responsibilities

- `mobile.rs`: the view-tree scan.
- `logcat`: `FATAL EXCEPTION` and `ANR in` markers.
- `roborazzi`: screenshot diffs in Kotlin/Compose repositories.

# Public interface

<!-- anvil:outline:start -->
- `function` `scan_uiautomator_xml` - `crates/anvil-qa/src/mobile.rs:135`
- `function` `scan_logcat` - `crates/anvil-qa/src/mobile/logcat.rs:13`
- `function` `scan_roborazzi_diffs` - `crates/anvil-qa/src/mobile/roborazzi.rs:11`
<!-- anvil:outline:end -->

# Invariants

- The scans only read device output and files; they do not drive the app.

# Dependencies

`adb` for device output and the QA model.

# Related

- [onboarding](../onboarding/overview.md)
- [web](../web/overview.md)
