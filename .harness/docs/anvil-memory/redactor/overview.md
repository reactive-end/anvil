---
type: Code Module
title: redactor
description: "Overview of the `redactor` module."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:47.850Z"
sources:
  - id: redactor
    resource: "../../../../crates/anvil-memory/src/redactor/"
    title: crates/anvil-memory/src/redactor/**
  - id: redactor.rs
    resource: "../../../../crates/anvil-memory/src/redactor.rs"
    title: crates/anvil-memory/src/redactor.rs
    last_modified: "2026-12-12T18:55:10-04:00"
x-anvil-paths:
  - crates/anvil-memory/src/redactor/**
  - crates/anvil-memory/src/redactor.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 16b8fa2c76a54d0f
---

# Purpose

Memories are shared through Git and issue reports are public, so a credential an agent pastes into one must be gone before anything is written.

# Responsibilities

- `redact_text`: removes `<private>` blocks, then `redactor/credentials` (secrets with a shape of their own: vendor prefixes, key blocks, a login in a URL, an AWS secret key in text about AWS), then `redactor/pairs` (secrets known by what names them: `DB_PASS=...`, `"token": "..."`, "the password is ...", `la clave es ...`, `curl -u user:...`).
- `redact_input` and `redact_record`: every free-text field and quote of a memory, on the way in and when a chunk is loaded.
- Not responsible for which files hold secrets: that is the hooks' [shell](../../anvil-hooks/shell/overview.md) `secrets`.

# Public interface

<!-- anvil:outline:start -->
- `function` `redact_text` - `crates/anvil-memory/src/redactor.rs:9`
- `function` `redact_input` - `crates/anvil-memory/src/redactor.rs:14`
- `function` `redact_record` - `crates/anvil-memory/src/redactor.rs:40`
- `function` `redact` - `crates/anvil-memory/src/redactor/credentials.rs:64`
- `function` `redact` - `crates/anvil-memory/src/redactor/pairs.rs:83`
<!-- anvil:outline:end -->

# Invariants

- An unclosed `<private>` or key block hides everything after it.
- A name alone proves little. Names that are always credentials (`password`, `api_key`) redact any literal; names that often are not (`token`, `secret`, `clave`) need a value that looks generated. Types, placeholders, variables and calls (`token: string`, `password: process.env.X`) stay readable.
- In Spanish `clave` is also a key of any kind, so prose about it is redacted only when the value mixes three kinds of character.

# Dependencies

Only `regex` and the memory model.

# Related

- [store](../store/overview.md)
- [issue_report](../../anvil-core/issue_report/overview.md), which receives this redactor to clean reports
