---
okf_version: "0.3"
---

# Subdirectories

* [canary](canary/index.md) - The planted honeytoken: a made-up secret whose appearance in an agent's call or result shows that something went looking for credentials.
* [commit_intent](commit_intent/index.md) - Compares the files a commit removes with what its message says, in the `commit-msg` git hook and before an agent's `git commit`.
* [compressor](compressor/index.md) - Token-bounded compression of build, test, and lint output for `anvil run`: one line on success, a capped failure summary otherwise, raw log archived.
* [config](config/index.md) - Schema and persistence of `.harness/config.json`: stacks, tools, rules, architecture, docs, QA, database, search, prerequisites, orchestrator, and the security guard.
* [diff_classifier](diff_classifier/index.md) - Classifies the changed files and hunks of a diff (docs, style, config, logic, contracts, UI, deps) to pick the verification tier `anvil check` runs.
* [diff_grep](diff_grep/index.md) - Token-bounded, noise-filtered diffs and gitignore-aware repository search (`anvil diff`, `anvil grep`, the MCP `grep` tool), annotated with enclosing symbols.
* [duplication](duplication/index.md) - Tier 0 check that rejects windows of added lines already present elsewhere in the repository, unless waived with `anvil-allow(duplication)`.
* [fs_util](fs_util/index.md) - Shared filesystem helpers: atomic writes, file locks, path relativization, JSONC stripping, and portable binary resolution.
* [git](git/index.md) - Fast, batched Git queries for checks: repository root, working-tree status, per-file diffs, and the line ranges the pending change touched.
* [isolation](isolation/index.md) - The project boundary: which paths outside the repository an agent may still reach, for the isolation guard and the global memory filter.
* [issue_report](issue_report/index.md) - Auto-issue: defects of Anvil that agents report are sanitized, queued per user, and filed on GitHub with the signed-in gh account when the user sends them.
* [loops](loops/index.md) - Specs, state paths, traces and agent usage parsing of the unattended loops run by anvil loop.
* [orchestrator_mode](orchestrator_mode/index.md) - The local orchestrator-mode switch and the file scopes delegated to executors, with a check for scopes that could touch the same file.
* [pins](pins/index.md) - Constraints the person pins for a repository; SessionStart puts them back in front of every new or compacted session.
* [ratchet](ratchet/index.md) - Governed linter ratchet: logs recurring agent mistakes as candidates, evaluates them with a triple filter, and promotes them to rules only with human approval.
* [review_gate](review_gate/index.md) - Review gate of orchestrator mode: a task with changed files closes only after the orchestrator read a review packet of its current content and approved it.
* [self_update](self_update/index.md) - anvil update: install the latest GitHub release in place of the running binary, by hand, or unasked once a day when the user chose `auto`; SessionStart says when a newer one exists.
* [sonar](sonar/index.md) - Opt-in SonarQube integration: reads `sonar-project.properties`, scores cognitive complexity locally as a Tier 0 check, and queries quality gates and issues through the Web API.
* [stack_detector](stack_detector/index.md) - Detects the stacks and tools of a single repository or a monorepo from its manifests, and the root files each stack legitimately needs.
* [stats](stats/index.md) - Telemetry for `anvil stats`: lock-free JSONL appends compacted into `.harness/.state/stats.json`, including the escape rate of review findings after a green check.
* [test_files](test_files/index.md) - Which files and Rust functions are tests, and the no-test-tampering rule that refuses a change which skips tests or drops assertions.
* [traits](traits/index.md) - The types every crate shares: diagnostics, AST facts, tool results with why a tool did not run, and the traits that keep the crate graph acyclic.
