---
type: Code Module
title: api
description: "API scenarios: HTTP calls to the running backend followed by database checks through Google MCP Toolbox, judged against expectations and recorded per run."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:27.911Z"
sources:
  - id: api
    resource: "../../../../crates/anvil-qa/src/api/"
    title: crates/anvil-qa/src/api/**
    last_modified: "2026-11-27T23:55:16-04:00"
  - id: api.rs
    resource: "../../../../crates/anvil-qa/src/api.rs"
    title: crates/anvil-qa/src/api.rs
    last_modified: "2026-11-27T19:44:50-04:00"
x-anvil-paths:
  - crates/anvil-qa/src/api/**
  - crates/anvil-qa/src/api.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Backend changes need end-to-end evidence; a scenario calls the real API and checks what landed in the database, without a test framework in the project.

# Responsibilities

- `spec`: scenario files (`.harness/qa/api/<name>.json`).
- `interpolate`: `{{variables}}`; `exec`: one step (call, judge, capture).
- `http` (`ureq`) and `db` (`toolbox invoke`): the calls.
- `eval`: expectations and captures; `run`: ordered runs recorded under `.harness/.state/qa/api/<run id>/`; `report` and `summary`: results for `report.json`, terminals, and `anvil check`.

# Public interface

<!-- anvil:outline:start -->
- `module` `db` - `crates/anvil-qa/src/api.rs:8`
- `module` `eval` - `crates/anvil-qa/src/api.rs:9`
- `module` `exec` - `crates/anvil-qa/src/api.rs:10`
- `module` `http` - `crates/anvil-qa/src/api.rs:11`
- `module` `interpolate` - `crates/anvil-qa/src/api.rs:12`
- `module` `report` - `crates/anvil-qa/src/api.rs:13`
- `module` `run` - `crates/anvil-qa/src/api.rs:14`
- `module` `spec` - `crates/anvil-qa/src/api.rs:15`
- `module` `summary` - `crates/anvil-qa/src/api.rs:16`
- `function` `scenarios_dir` - `crates/anvil-qa/src/api.rs:25`
- `constant` `SELECT_TOOL` - `crates/anvil-qa/src/api/db.rs:13`
- `constant` `DOWNLOAD_HINT` - `crates/anvil-qa/src/api/db.rs:16`
- `interface` `DbClient` - `crates/anvil-qa/src/api/db.rs:28`
- `method` `invoke` - `crates/anvil-qa/src/api/db.rs:30`
- `function` `select` - `crates/anvil-qa/src/api/db.rs:34`
- `function` `ensure_read_only` - `crates/anvil-qa/src/api/db.rs:40`
- `class` `ToolboxClient` - `crates/anvil-qa/src/api/db.rs:117`
- `method` `new` - `crates/anvil-qa/src/api/db.rs:128`
- `method` `stdio_command` - `crates/anvil-qa/src/api/db.rs:140`
- `method` `program` - `crates/anvil-qa/src/api/db.rs:148`
- `method` `config` - `crates/anvil-qa/src/api/db.rs:153`
- `method` `version` - `crates/anvil-qa/src/api/db.rs:158`
- `class` `Mismatch` - `crates/anvil-qa/src/api/eval.rs:19`
- `method` `message` - `crates/anvil-qa/src/api/eval.rs:27`
- `function` `values_equal` - `crates/anvil-qa/src/api/eval.rs:33`
- `function` `preview` - `crates/anvil-qa/src/api/eval.rs:64`
- `function` `snippet` - `crates/anvil-qa/src/api/eval.rs:80`
- `function` `check_http` - `crates/anvil-qa/src/api/eval.rs:91`
- `function` `check_db` - `crates/anvil-qa/src/api/eval.rs:149`
- `function` `capture_values` - `crates/anvil-qa/src/api/eval.rs:173`
- `class` `StepContext` - `crates/anvil-qa/src/api/exec.rs:16`
- `function` `run_step` - `crates/anvil-qa/src/api/exec.rs:22`
- `constant` `BODY_READ_CAP` - `crates/anvil-qa/src/api/http.rs:11`
- `constant` `REQUEST_TIMEOUT` - `crates/anvil-qa/src/api/http.rs:14`
- `class` `Payload` - `crates/anvil-qa/src/api/http.rs:18`
- `class` `Request` - `crates/anvil-qa/src/api/http.rs:26`
- `class` `HttpResponse` - `crates/anvil-qa/src/api/http.rs:35`
- `method` `header` - `crates/anvil-qa/src/api/http.rs:47`
- `function` `resolve_url` - `crates/anvil-qa/src/api/http.rs:54`
- `function` `send` - `crates/anvil-qa/src/api/http.rs:65`
- `typealias` `Vars` - `crates/anvil-qa/src/api/interpolate.rs:13`
- `constant` `RUN_VAR` - `crates/anvil-qa/src/api/interpolate.rs:16`
- `function` `value` - `crates/anvil-qa/src/api/interpolate.rs:19`
- `function` `text` - `crates/anvil-qa/src/api/interpolate.rs:38`
- `function` `sql` - `crates/anvil-qa/src/api/interpolate.rs:44`
- `class` `StepStatus` - `crates/anvil-qa/src/api/report.rs:14`
- `class` `StepReport` - `crates/anvil-qa/src/api/report.rs:23`
- `method` `start` - `crates/anvil-qa/src/api/report.rs:45`
- `method` `skipped` - `crates/anvil-qa/src/api/report.rs:60`
- `method` `fail` - `crates/anvil-qa/src/api/report.rs:68`
- `class` `ScenarioReport` - `crates/anvil-qa/src/api/report.rs:77`
- `method` `errored` - `crates/anvil-qa/src/api/report.rs:91`
- `method` `finalize` - `crates/anvil-qa/src/api/report.rs:103`
- `class` `RunSummary` - `crates/anvil-qa/src/api/report.rs:111`
- `method` `new` - `crates/anvil-qa/src/api/report.rs:125`
- `constant` `API_RUNS_SUBDIR` - `crates/anvil-qa/src/api/run.rs:19`
- `constant` `REPORT_FILE` - `crates/anvil-qa/src/api/run.rs:22`
- `function` `new_run_id` - `crates/anvil-qa/src/api/run.rs:27`
- `function` `run_scenarios` - `crates/anvil-qa/src/api/run.rs:38`
- `function` `last_pass` - `crates/anvil-qa/src/api/run.rs:80`
- ... and 23 more exported symbols
<!-- anvil:outline:end -->

# Invariants

- Each run is recorded under its own run id; earlier runs are not overwritten.

# Dependencies

The server control of [flows](../flows/overview.md), Google MCP Toolbox for Databases, and `anvil-core` config (`qa`, `db`).

# Related

- [flows](../flows/overview.md)
- [web](../web/overview.md)
