---
type: Code Module
title: rules
description: "Tier 0 AST rules run on each changed file: escape hatches, deferred-work markers, narrative comments, swallowed errors, debug leftovers, commented-out code, `any`, barrels, and root hygiene."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:37.380Z"
sources:
  - id: rules
    resource: "../../../../crates/anvil-ast/src/rules/"
    title: crates/anvil-ast/src/rules/**
    last_modified: "2026-11-30T18:14:30-04:00"
  - id: rules.rs
    resource: "../../../../crates/anvil-ast/src/rules.rs"
    title: crates/anvil-ast/src/rules.rs
    last_modified: "2026-11-30T02:19:03-04:00"
x-anvil-paths:
  - crates/anvil-ast/src/rules/**
  - crates/anvil-ast/src/rules.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: c2ea5e102c95b645
---

# Purpose

These are the deterministic, sub-second checks that keep agent output clean before anything slower runs; they share the AST walk of the extractors.

# Responsibilities

The Tier 0 rules `anvil check` and the edit hooks run on each changed file during the single
AST walk: escape hatches, deferred-work markers, narrative comments, swallowed errors,
debugging leftovers (`console.log` in a TypeScript/JavaScript module, `debugger`, `dbg!`,
`breakpoint()`, Dart `print()` in `lib/` and `debugger()`, PHP `dd()`), commented-out code, explicit `any`, barrels, PHP strict types and
root hygiene. It reports findings; deciding which ones block is the caller's job.

# Public interface

<!-- anvil:outline:start -->
- `module` `assumptions` - `crates/anvil-ast/src/rules.rs:3`
- `module` `barrels` - `crates/anvil-ast/src/rules.rs:4`
- `module` `commented_code` - `crates/anvil-ast/src/rules.rs:5`
- `module` `comments` - `crates/anvil-ast/src/rules.rs:6`
- `module` `debug_helpers` - `crates/anvil-ast/src/rules.rs:7`
- `module` `escape_hatches` - `crates/anvil-ast/src/rules.rs:8`
- `module` `php_hygiene` - `crates/anvil-ast/src/rules.rs:9`
- `module` `root_hygiene` - `crates/anvil-ast/src/rules.rs:10`
- `module` `strict_types` - `crates/anvil-ast/src/rules.rs:11`
- `module` `swallowed_errors` - `crates/anvil-ast/src/rules.rs:12`
- `constant` `NEW_CODE_ONLY_RULES` - `crates/anvil-ast/src/rules.rs:24`
- `function` `has_new_code_only_findings` - `crates/anvil-ast/src/rules.rs:28`
- `function` `retain_new_code_findings` - `crates/anvil-ast/src/rules.rs:35`
- `class` `RuleState` - `crates/anvil-ast/src/rules.rs:50`
- `method` `new` - `crates/anvil-ast/src/rules.rs:63`
- `method` `line_text` - `crates/anvil-ast/src/rules.rs:84`
- `function` `is_comment_kind` - `crates/anvil-ast/src/rules.rs:91`
- `function` `has_anvil_allow` - `crates/anvil-ast/src/rules.rs:108`
- `class` `Finding` - `crates/anvil-ast/src/rules.rs:124`
- `function` `report_error` - `crates/anvil-ast/src/rules.rs:132`
- `function` `check_node` - `crates/anvil-ast/src/rules.rs:170`
- `function` `check_file_level` - `crates/anvil-ast/src/rules.rs:187`
- `function` `check_node` - `crates/anvil-ast/src/rules/assumptions.rs:11`
- `function` `check_barrel` - `crates/anvil-ast/src/rules/barrels.rs:9`
- `constant` `RULE` - `crates/anvil-ast/src/rules/commented_code.rs:16`
- `function` `check_comment_node` - `crates/anvil-ast/src/rules/commented_code.rs:25`
- `function` `check_comment_node` - `crates/anvil-ast/src/rules/comments.rs:15`
- `constant` `RULE` - `crates/anvil-ast/src/rules/debug_helpers.rs:17`
- `function` `check_node` - `crates/anvil-ast/src/rules/debug_helpers.rs:25`
- `function` `check_comment_escape` - `crates/anvil-ast/src/rules/escape_hatches.rs:15`
- `function` `check_ast_escape` - `crates/anvil-ast/src/rules/escape_hatches.rs:81`
- `function` `check_node` - `crates/anvil-ast/src/rules/php_hygiene.rs:11`
- `function` `check_root_hygiene` - `crates/anvil-ast/src/rules/root_hygiene.rs:11`
- `function` `check_node` - `crates/anvil-ast/src/rules/strict_types.rs:10`
- `function` `check_php_strict_types` - `crates/anvil-ast/src/rules/strict_types.rs:19`
- `constant` `RULE` - `crates/anvil-ast/src/rules/swallowed_errors.rs:16`
- `function` `check_node` - `crates/anvil-ast/src/rules/swallowed_errors.rs:19`
<!-- anvil:outline:end -->

# Invariants

- Every finding names one rule id and can be silenced only by a structured
  `anvil-allow(<rule>): <reason> [<ref>]` inside a real comment on its line or the line above.
- `NEW_CODE_ONLY_RULES` (`no-swallowed-errors`, `no-debug-helpers`, `no-commented-out-code`)
  judge the pending change, not old code: `retain_new_code_findings` keeps such a finding only
  when the change added a line in `line..=end_line` or removed lines inside it (a catch emptied
  by deleting its only statement counts).
- Analysis never depends on the diff, so its results can be cached by content; the diff filter
  runs afterwards.

# Dependencies

`anvil-core` for diagnostics, config and `git::LineChanges`; the tree-sitter grammars of
`parser` (also used to re-parse commented-out text in the file's own language).

# Related

- [extractors](../extractors/overview.md)
- [git](../../anvil-core/git/overview.md)
