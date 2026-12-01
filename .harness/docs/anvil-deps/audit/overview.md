---
type: Code Module
title: audit
description: "Tier 2 dependency health audit across npm, PyPI, pub.dev, Maven, Cargo, and Composer: deprecated or stale packages, fetched in bounded parallel with a TTL cache."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:21.369Z"
sources:
  - id: audit
    resource: "../../../../crates/anvil-deps/src/audit/"
    title: crates/anvil-deps/src/audit/**
    last_modified: "2026-11-27T15:26:14-04:00"
  - id: audit.rs
    resource: "../../../../crates/anvil-deps/src/audit.rs"
    title: crates/anvil-deps/src/audit.rs
    last_modified: "2026-11-29T11:18:41-04:00"
x-anvil-paths:
  - crates/anvil-deps/src/audit/**
  - crates/anvil-deps/src/audit.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Agents add dependencies freely; the audit flags the ones that are deprecated or unmaintained before they settle in.

# Responsibilities

- `audit.rs`: collects the manifests, consults the cache, and reports.
- `worker`: bounded parallel registry fetching and the health policy (deprecated, older than the staleness limit).

# Public interface

<!-- anvil:outline:start -->
- `class` `LiveRegistryFetcher` - `crates/anvil-deps/src/audit.rs:34`
- `class` `AuditOptions` - `crates/anvil-deps/src/audit.rs:70`
- `method` `from_repo` - `crates/anvil-deps/src/audit.rs:91`
- `function` `is_supported_manifest` - `crates/anvil-deps/src/audit.rs:108`
- `function` `parse_manifest` - `crates/anvil-deps/src/audit.rs:125`
- `function` `audit_changed_files` - `crates/anvil-deps/src/audit.rs:147`
- `function` `audit_manifests` - `crates/anvil-deps/src/audit.rs:159`
- `function` `fetch_misses_bounded` - `crates/anvil-deps/src/audit/worker.rs:16`
- `function` `evaluate_health` - `crates/anvil-deps/src/audit/worker.rs:96`
<!-- anvil:outline:end -->

# Invariants

- Registry answers are cached with a TTL, so repeated audits do not hit the registries.
- Parallelism is bounded.

# Dependencies

The registry clients of `anvil-deps` (npm, PyPI, pub.dev, [maven](../maven/overview.md), Cargo, Composer), [lockfile](../lockfile/overview.md), and `anvil-core`.

# Related

- [lockfile](../lockfile/overview.md)
- [maven](../maven/overview.md)
