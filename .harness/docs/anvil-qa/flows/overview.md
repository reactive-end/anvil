---
type: Code Module
title: flows
description: "Repeatable browser flows: scripted steps with network, text, and visual expectations, run through Playwright and compared with stored screenshot baselines."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:28.239Z"
sources:
  - id: flows
    resource: "../../../../crates/anvil-qa/src/flows/"
    title: crates/anvil-qa/src/flows/**
    last_modified: "2026-11-27T19:44:50-04:00"
  - id: flows.rs
    resource: "../../../../crates/anvil-qa/src/flows.rs"
    title: crates/anvil-qa/src/flows.rs
    last_modified: "2026-11-27T17:43:04-04:00"
x-anvil-paths:
  - crates/anvil-qa/src/flows/**
  - crates/anvil-qa/src/flows.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

UI changes need checks a person would otherwise click through; a flow file describes them once and runs the same way every time.

# Responsibilities

- `spec`: flow files (`.harness/qa/flows/<name>.json`).
- `plan`: turns a flow into a standalone Playwright script (the embedded `flow_runner.js`).
- `run`: executes it in a real browser; `eval`: judges what was observed; `diff`: pixel comparison with baselines.
- `server`: starts, waits for, and stops the app under test; `report` and `summary`: results.

# Public interface

<!-- anvil:outline:start -->
- `module` `diff` - `crates/anvil-qa/src/flows.rs:8`
- `module` `eval` - `crates/anvil-qa/src/flows.rs:9`
- `module` `plan` - `crates/anvil-qa/src/flows.rs:10`
- `module` `report` - `crates/anvil-qa/src/flows.rs:11`
- `module` `run` - `crates/anvil-qa/src/flows.rs:12`
- `module` `server` - `crates/anvil-qa/src/flows.rs:13`
- `module` `spec` - `crates/anvil-qa/src/flows.rs:14`
- `module` `summary` - `crates/anvil-qa/src/flows.rs:15`
- `function` `flows_dir` - `crates/anvil-qa/src/flows.rs:22`
- `constant` `CHANNEL_TOLERANCE` - `crates/anvil-qa/src/flows/diff.rs:11`
- `class` `PixelDiff` - `crates/anvil-qa/src/flows/diff.rs:15`
- `method` `ratio` - `crates/anvil-qa/src/flows/diff.rs:22`
- `function` `diff_images` - `crates/anvil-qa/src/flows/diff.rs:29`
- `function` `compare_files` - `crates/anvil-qa/src/flows/diff.rs:58`
- `class` `RawRun` - `crates/anvil-qa/src/flows/eval.rs:12`
- `class` `RawStep` - `crates/anvil-qa/src/flows/eval.rs:29`
- `class` `RawConsole` - `crates/anvil-qa/src/flows/eval.rs:52`
- `class` `RawShot` - `crates/anvil-qa/src/flows/eval.rs:61`
- `class` `Evaluation` - `crates/anvil-qa/src/flows/eval.rs:68`
- `function` `evaluate` - `crates/anvil-qa/src/flows/eval.rs:75`
- `constant` `FLOW_RUNNER_SCRIPT` - `crates/anvil-qa/src/flows/plan.rs:12`
- `function` `resolve_url` - `crates/anvil-qa/src/flows/plan.rs:17`
- `function` `build_flow_script` - `crates/anvil-qa/src/flows/plan.rs:28`
- `function` `playwright_search_dirs` - `crates/anvil-qa/src/flows/plan.rs:103`
- `class` `NetworkEntry` - `crates/anvil-qa/src/flows/report.rs:9`
- `method` `brief` - `crates/anvil-qa/src/flows/report.rs:27`
- `method` `is_error` - `crates/anvil-qa/src/flows/report.rs:37`
- `class` `StepStatus` - `crates/anvil-qa/src/flows/report.rs:45`
- `class` `StepResult` - `crates/anvil-qa/src/flows/report.rs:54`
- `class` `BaselineStatus` - `crates/anvil-qa/src/flows/report.rs:68`
- `method` `failed` - `crates/anvil-qa/src/flows/report.rs:89`
- `class` `ScreenshotResult` - `crates/anvil-qa/src/flows/report.rs:96`
- `class` `FlowReport` - `crates/anvil-qa/src/flows/report.rs:104`
- `method` `errored` - `crates/anvil-qa/src/flows/report.rs:128`
- `method` `empty` - `crates/anvil-qa/src/flows/report.rs:133`
- `method` `finalize` - `crates/anvil-qa/src/flows/report.rs:152`
- `method` `unexpected_errors` - `crates/anvil-qa/src/flows/report.rs:161`
- `class` `RunSummary` - `crates/anvil-qa/src/flows/report.rs:174`
- `method` `new` - `crates/anvil-qa/src/flows/report.rs:183`
- `constant` `BASELINE_DIR` - `crates/anvil-qa/src/flows/run.rs:19`
- `constant` `RUNS_DIR` - `crates/anvil-qa/src/flows/run.rs:22`
- `function` `runs_dir` - `crates/anvil-qa/src/flows/run.rs:28`
- `function` `new_run_id` - `crates/anvil-qa/src/flows/run.rs:37`
- `function` `baseline_path` - `crates/anvil-qa/src/flows/run.rs:42`
- `function` `run_flows` - `crates/anvil-qa/src/flows/run.rs:47`
- `function` `can_store_baselines` - `crates/anvil-qa/src/flows/run.rs:150`
- `function` `store_baselines` - `crates/anvil-qa/src/flows/run.rs:158`
- `function` `answers` - `crates/anvil-qa/src/flows/server.rs:13`
- `class` `AppTarget` - `crates/anvil-qa/src/flows/server.rs:24`
- `method` `web` - `crates/anvil-qa/src/flows/server.rs:36`
- `method` `api` - `crates/anvil-qa/src/flows/server.rs:47`
- `function` `ensure_app` - `crates/anvil-qa/src/flows/server.rs:61`
- `function` `ensure_api` - `crates/anvil-qa/src/flows/server.rs:66`
- `class` `AppProcess` - `crates/anvil-qa/src/flows/server.rs:90`
- `method` `start` - `crates/anvil-qa/src/flows/server.rs:97`
- `method` `wait_ready` - `crates/anvil-qa/src/flows/server.rs:116`
- `method` `stop` - `crates/anvil-qa/src/flows/server.rs:150`
- `constant` `MAX_WAIT_MS` - `crates/anvil-qa/src/flows/spec.rs:14`
- `constant` `DEFAULT_STEP_TIMEOUT_MS` - `crates/anvil-qa/src/flows/spec.rs:17`
- `class` `FlowViewport` - `crates/anvil-qa/src/flows/spec.rs:22`
- ... and 22 more exported symbols
<!-- anvil:outline:end -->

# Invariants

- The Rust side judges the expectations; the browser script only observes and reports.

# Dependencies

Playwright in the project or on the machine, [scripts](../scripts/overview.md), and `anvil-core` config (`qa`).

# Related

- [scripts](../scripts/overview.md)
- [web](../web/overview.md)
- [api](../api/overview.md)
