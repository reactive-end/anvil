---
type: Code Module
title: onboarding
description: "QA onboarding: detects the project's UI platform, probes the local QA tools, and stores the chosen driver."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:28.853Z"
sources:
  - id: onboarding
    resource: "../../../../crates/anvil-qa/src/onboarding/"
    title: crates/anvil-qa/src/onboarding/**
    last_modified: "2026-11-26T09:03:34-04:00"
  - id: onboarding.rs
    resource: "../../../../crates/anvil-qa/src/onboarding.rs"
    title: crates/anvil-qa/src/onboarding.rs
    last_modified: "2026-11-26T09:03:34-04:00"
x-anvil-paths:
  - crates/anvil-qa/src/onboarding/**
  - crates/anvil-qa/src/onboarding.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Visual QA needs a driver (Playwright, the IDE browser, adb); onboarding finds what the machine has and records the choice once.

# Responsibilities

- `onboarding.rs`: platform detection and driver persistence.
- `options`: tool probing and the catalog of driver options.

# Public interface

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

# Invariants

- The chosen driver is persisted and reused until onboarding runs again.

# Dependencies

The QA model and `anvil-core` config.

# Related

- [web](../web/overview.md)
- [mobile](../mobile/overview.md)
