---
type: Code Module
title: ratchet
description: "Governed linter ratchet: logs recurring agent mistakes as candidates, evaluates them with a triple filter, and promotes them to rules only with human approval."
status: draft
generated:
  by: anvil/0.11.2
  at: "2026-12-01T13:17:19.809Z"
sources:
  - id: ratchet
    resource: "../../../../crates/anvil-core/src/ratchet/"
    title: crates/anvil-core/src/ratchet/**
    last_modified: "2026-11-30T02:19:03-04:00"
  - id: ratchet.rs
    resource: "../../../../crates/anvil-core/src/ratchet.rs"
    title: crates/anvil-core/src/ratchet.rs
    last_modified: "2026-11-25T18:27:05-04:00"
x-anvil-paths:
  - crates/anvil-core/src/ratchet/**
  - crates/anvil-core/src/ratchet.rs
x-anvil-synced-commit: db2aded14f2c
---

# Purpose

Repeated mistakes should become deterministic rules, but rules added in the moment cause fatigue and false positives; the ratchet graduates them in retrospect, with evidence and a person's approval.

# Responsibilities

- `ratchet.rs`: candidate logging, evaluation, and promotion (`anvil ratchet log|list|review|test|promote`).
- `eval`: runs promoted rules and benchmarks a candidate's regex across the repository.
- `matcher`: file globs, language targets, and suppression inside comments.
- `types`: candidates, evaluations, and promoted rules.

# Public interface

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
- `function` `evaluate_promoted_rules` - `crates/anvil-core/src/ratchet/eval.rs:191`
- `function` `test_candidate` - `crates/anvil-core/src/ratchet/eval.rs:201`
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

# Invariants

- A candidate becomes a rule only after the triple filter and an explicit human approval.
- A match inside a comment is not a finding.

# Dependencies

`fs_util` and the shared traits of `anvil-core`.

# Related

- [orchestrator_mode](../orchestrator_mode/overview.md)
