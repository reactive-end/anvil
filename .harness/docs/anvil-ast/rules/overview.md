---
type: Code Module
title: rules
description: "9 source files, 29 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:05.731Z"
x-anvil-paths:
  - crates/anvil-ast/src/rules/**
  - crates/anvil-ast/src/rules.rs
x-anvil-synced-commit: db88ea78dc1b
---
# rules

## Purpose

9 source files, 29 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `assumptions` - `crates/anvil-ast/src/rules.rs:3`
- `module` `barrels` - `crates/anvil-ast/src/rules.rs:4`
- `module` `comments` - `crates/anvil-ast/src/rules.rs:5`
- `module` `escape_hatches` - `crates/anvil-ast/src/rules.rs:6`
- `module` `php_hygiene` - `crates/anvil-ast/src/rules.rs:7`
- `module` `root_hygiene` - `crates/anvil-ast/src/rules.rs:8`
- `module` `strict_types` - `crates/anvil-ast/src/rules.rs:9`
- `module` `swallowed_errors` - `crates/anvil-ast/src/rules.rs:10`
- `constant` `NEW_CODE_ONLY_RULES` - `crates/anvil-ast/src/rules.rs:22`
- `function` `has_new_code_only_findings` - `crates/anvil-ast/src/rules.rs:25`
- `function` `retain_new_code_findings` - `crates/anvil-ast/src/rules.rs:31`
- `class` `RuleState` - `crates/anvil-ast/src/rules.rs:47`
- `method` `new` - `crates/anvil-ast/src/rules.rs:60`
- `method` `line_text` - `crates/anvil-ast/src/rules.rs:81`
- `function` `is_comment_kind` - `crates/anvil-ast/src/rules.rs:88`
- `function` `has_anvil_allow` - `crates/anvil-ast/src/rules.rs:105`
- `function` `check_node` - `crates/anvil-ast/src/rules.rs:141`
- `function` `check_file_level` - `crates/anvil-ast/src/rules.rs:156`
- `function` `check_node` - `crates/anvil-ast/src/rules/assumptions.rs:11`
- `function` `check_barrel` - `crates/anvil-ast/src/rules/barrels.rs:9`
- `function` `check_comment_node` - `crates/anvil-ast/src/rules/comments.rs:15`
- `function` `check_comment_escape` - `crates/anvil-ast/src/rules/escape_hatches.rs:15`
- `function` `check_ast_escape` - `crates/anvil-ast/src/rules/escape_hatches.rs:81`
- `function` `check_node` - `crates/anvil-ast/src/rules/php_hygiene.rs:11`
- `function` `check_root_hygiene` - `crates/anvil-ast/src/rules/root_hygiene.rs:11`
- `function` `check_node` - `crates/anvil-ast/src/rules/strict_types.rs:10`
- `function` `check_php_strict_types` - `crates/anvil-ast/src/rules/strict_types.rs:19`
- `constant` `RULE` - `crates/anvil-ast/src/rules/swallowed_errors.rs:16`
- `function` `check_node` - `crates/anvil-ast/src/rules/swallowed_errors.rs:19`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
