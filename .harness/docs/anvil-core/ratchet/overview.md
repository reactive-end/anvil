---
type: Code Module
title: ratchet
description: "4 source files, 35 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:25:03.614Z"
x-anvil-paths:
  - crates/anvil-core/src/ratchet/**
  - crates/anvil-core/src/ratchet.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: eed815a755655aff
---
# ratchet

## Purpose

4 source files, 35 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `eval` - `crates/anvil-core/src/ratchet.rs:3`
- `module` `types` - `crates/anvil-core/src/ratchet.rs:5`
- `constant` `MAX_RUNTIME_MS` - `crates/anvil-core/src/ratchet.rs:29`
- `function` `candidates_dir` - `crates/anvil-core/src/ratchet.rs:31`
- `function` `rules_dir` - `crates/anvil-core/src/ratchet.rs:35`
- `function` `log_candidate` - `crates/anvil-core/src/ratchet.rs:40`
- `function` `log_candidate_with_options` - `crates/anvil-core/src/ratchet.rs:45`
- `function` `list_candidates` - `crates/anvil-core/src/ratchet.rs:103`
- `function` `list_rules` - `crates/anvil-core/src/ratchet.rs:108`
- `function` `evaluate_candidate` - `crates/anvil-core/src/ratchet.rs:113`
- `function` `promote_candidate` - `crates/anvil-core/src/ratchet.rs:169`
- `function` `promote_candidate_with_severity` - `crates/anvil-core/src/ratchet.rs:174`
- `function` `load_candidate` - `crates/anvil-core/src/ratchet.rs:211`
- `function` `save_candidate` - `crates/anvil-core/src/ratchet.rs:218`
- `class` `CandidateTestMatch` - `crates/anvil-core/src/ratchet/eval.rs:24`
- `class` `CandidateTestReport` - `crates/anvil-core/src/ratchet/eval.rs:32`
- `class` `CompiledPromotedRules` - `crates/anvil-core/src/ratchet/eval.rs:44`
- `method` `len` - `crates/anvil-core/src/ratchet/eval.rs:63`
- `method` `is_empty` - `crates/anvil-core/src/ratchet/eval.rs:68`
- `function` `load_promoted_rules` - `crates/anvil-core/src/ratchet/eval.rs:74`
- `function` `compile_promoted_rules` - `crates/anvil-core/src/ratchet/eval.rs:79`
- `function` `evaluate_compiled` - `crates/anvil-core/src/ratchet/eval.rs:105`
- `function` `evaluate_promoted_rules` - `crates/anvil-core/src/ratchet/eval.rs:190`
- `function` `test_candidate` - `crates/anvil-core/src/ratchet/eval.rs:200`
- `function` `matches_target` - `crates/anvil-core/src/ratchet/matcher.rs:8`
- `function` `glob_matches` - `crates/anvil-core/src/ratchet/matcher.rs:44`
- `function` `is_suppressed` - `crates/anvil-core/src/ratchet/matcher.rs:96`
- `function` `is_match_in_comment_or_string` - `crates/anvil-core/src/ratchet/matcher.rs:167`
- `function` `collect_repo_files` - `crates/anvil-core/src/ratchet/matcher.rs:252`
- `class` `CandidateInput` - `crates/anvil-core/src/ratchet/types.rs:10`
- `class` `CandidateOptions` - `crates/anvil-core/src/ratchet/types.rs:23`
- `class` `RatchetCandidate` - `crates/anvil-core/src/ratchet/types.rs:32`
- `typealias` `RuleCandidate` - `crates/anvil-core/src/ratchet/types.rs:59`
- `class` `RatchetEvaluation` - `crates/anvil-core/src/ratchet/types.rs:63`
- `class` `PromotedRule` - `crates/anvil-core/src/ratchet/types.rs:75`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
