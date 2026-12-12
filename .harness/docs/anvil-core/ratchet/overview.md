---
type: Code Module
title: ratchet
description: "Governed linter ratchet: logs recurring agent mistakes as candidates, evaluates them with a triple filter, and promotes them to rules only with human approval."
status: draft
generated:
  by: anvil/0.13.2
  at: "2026-12-12T23:06:00.968Z"
sources:
  - id: ratchet
    resource: "../../../../crates/anvil-core/src/ratchet/"
    title: crates/anvil-core/src/ratchet/**
    last_modified: "2026-12-12T18:46:45-04:00"
  - id: ratchet.rs
    resource: "../../../../crates/anvil-core/src/ratchet.rs"
    title: crates/anvil-core/src/ratchet.rs
    last_modified: "2026-12-12T18:46:45-04:00"
x-anvil-paths:
  - crates/anvil-core/src/ratchet/**
  - crates/anvil-core/src/ratchet.rs
x-anvil-synced-commit: 19f42e6553a9
---

# Purpose

Repeated mistakes should become deterministic rules, but rules added in the moment cause fatigue and false positives; the ratchet graduates them in retrospect, with evidence and a person's approval.

# Responsibilities

- `ratchet.rs`: candidate logging, evaluation, and promotion (`anvil ratchet log|list|review|test|promote`).
- `eval`: runs promoted rules and benchmarks a candidate's regex across the repository.
- `matcher`: file globs, language targets, and suppression inside comments.
- `types`: candidates, evaluations, and promoted rules.
- `lifecycle`: every promoted rule keeps a `reason` (the first mistake seen), a `fix` shown with each finding, and a `review_after` date (180 days after promotion); `audit` proposes keep, review or retire from that date and the rule's hits in `anvil stats`, `renew` sets the next date, `retire` moves the rule to `.harness/rules/retired/` with the reason.

# Public interface

<!-- anvil:outline:start -->
- `module` `eval` - `crates/anvil-core/src/ratchet.rs:3`
- `module` `lifecycle` - `crates/anvil-core/src/ratchet.rs:4`
- `module` `types` - `crates/anvil-core/src/ratchet.rs:6`
- `constant` `MAX_RUNTIME_MS` - `crates/anvil-core/src/ratchet.rs:30`
- `function` `candidates_dir` - `crates/anvil-core/src/ratchet.rs:32`
- `function` `rules_dir` - `crates/anvil-core/src/ratchet.rs:36`
- `function` `log_candidate` - `crates/anvil-core/src/ratchet.rs:41`
- `function` `log_candidate_with_options` - `crates/anvil-core/src/ratchet.rs:46`
- `function` `list_candidates` - `crates/anvil-core/src/ratchet.rs:105`
- `function` `list_rules` - `crates/anvil-core/src/ratchet.rs:110`
- `function` `evaluate_candidate` - `crates/anvil-core/src/ratchet.rs:115`
- `function` `promote_candidate` - `crates/anvil-core/src/ratchet.rs:171`
- `function` `promote_candidate_with_severity` - `crates/anvil-core/src/ratchet.rs:176`
- `function` `load_candidate` - `crates/anvil-core/src/ratchet.rs:216`
- `function` `save_candidate` - `crates/anvil-core/src/ratchet.rs:223`
- `class` `CandidateTestMatch` - `crates/anvil-core/src/ratchet/eval.rs:24`
- `class` `CandidateTestReport` - `crates/anvil-core/src/ratchet/eval.rs:32`
- `class` `CompiledPromotedRules` - `crates/anvil-core/src/ratchet/eval.rs:44`
- `method` `len` - `crates/anvil-core/src/ratchet/eval.rs:64`
- `method` `is_empty` - `crates/anvil-core/src/ratchet/eval.rs:69`
- `function` `load_promoted_rules` - `crates/anvil-core/src/ratchet/eval.rs:75`
- `function` `compile_promoted_rules` - `crates/anvil-core/src/ratchet/eval.rs:80`
- `function` `evaluate_compiled` - `crates/anvil-core/src/ratchet/eval.rs:107`
- `function` `evaluate_promoted_rules` - `crates/anvil-core/src/ratchet/eval.rs:199`
- `function` `test_candidate` - `crates/anvil-core/src/ratchet/eval.rs:209`
- `constant` `REVIEW_AFTER_DAYS` - `crates/anvil-core/src/ratchet/lifecycle.rs:18`
- `class` `Proposal` - `crates/anvil-core/src/ratchet/lifecycle.rs:23`
- `class` `RuleAudit` - `crates/anvil-core/src/ratchet/lifecycle.rs:34`
- `class` `RetiredRule` - `crates/anvil-core/src/ratchet/lifecycle.rs:47`
- `function` `review_date` - `crates/anvil-core/src/ratchet/lifecycle.rs:55`
- `function` `audit_rules` - `crates/anvil-core/src/ratchet/lifecycle.rs:60`
- `function` `retire_rule` - `crates/anvil-core/src/ratchet/lifecycle.rs:91`
- `function` `renew_rule` - `crates/anvil-core/src/ratchet/lifecycle.rs:111`
- `function` `matches_target` - `crates/anvil-core/src/ratchet/matcher.rs:8`
- `function` `glob_matches` - `crates/anvil-core/src/ratchet/matcher.rs:44`
- `function` `is_suppressed` - `crates/anvil-core/src/ratchet/matcher.rs:96`
- `function` `is_match_in_comment_or_string` - `crates/anvil-core/src/ratchet/matcher.rs:167`
- `function` `collect_repo_files` - `crates/anvil-core/src/ratchet/matcher.rs:252`
- `class` `CandidateInput` - `crates/anvil-core/src/ratchet/types.rs:10`
- `class` `CandidateOptions` - `crates/anvil-core/src/ratchet/types.rs:23`
- `class` `RatchetCandidate` - `crates/anvil-core/src/ratchet/types.rs:34`
- `typealias` `RuleCandidate` - `crates/anvil-core/src/ratchet/types.rs:64`
- `class` `RatchetEvaluation` - `crates/anvil-core/src/ratchet/types.rs:68`
- `class` `PromotedRule` - `crates/anvil-core/src/ratchet/types.rs:80`
<!-- anvil:outline:end -->

# Invariants

- A candidate becomes a rule only after the triple filter and an explicit human approval.
- A match inside a comment is not a finding.
- A rule is never retired or renewed by an agent on its own: both are reserved for the person in orchestrator mode, and a retired rule stays on record instead of being deleted.

# Dependencies

`fs_util` and the shared traits of `anvil-core`.

# Related

- [orchestrator_mode](../orchestrator_mode/overview.md)
