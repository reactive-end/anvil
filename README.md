<p align="center"><img src="docs/anvil-logo.svg" alt="Anvil: Native AI Engineering Harness, powered by Apilynk" width="860"></p>

# Anvil

**Anvil** is a native Rust AI engineering harness built for **Antigravity**, **Claude Code**, **Cursor**, **Windsurf**, and **Codex**.

What each one gets differs. Every tool gets the CLI, the MCP server, the synced instructions and the Git hooks. Only **Claude Code** and **Antigravity** run Anvil's lifecycle hooks, so only there do the Security Guard, project isolation, Token Guard, search cascade and end-of-turn gates act. **Cursor**, **Windsurf** and **Codex** have no hooks Anvil can use: nothing there stops a dangerous command, and `anvil check` and the Git hooks are what verifies the work.

Packaged as a single native binary with zero external runtime dependencies, **Anvil** enforces deterministic engineering discipline across AI-assisted workflows: tiered verification, multi-language AST analysis, an incremental code graph, sandboxed **Code Mode**, progressive-disclosure persistent memory, conflict-free team task tracking, and strict token-budget control.

## Overview

Instead of relying on bloated prompt instructions or manual verification habits, **Anvil** keeps `.harness/` as the repository's single source of truth and wires directly into the agent lifecycle through thin adapters, hooks, interactive terminal setup, and a unified MCP server.

- **Multi-language & multi-repo:** supports TypeScript/JavaScript, React, Vue/Svelte SFC, Angular, NestJS, Next.js, Astro, Vite, Python, Kotlin/Android, Flutter/Dart, Rust, PHP 8.x / Laravel (API, Blade, Inertia, and Livewire), and **Godot 4** (GDScript, `.tscn`, `.gdshader`) across single repositories, monorepos, and thin-umbrella multi-repo workspaces.
- **Token-efficient & Code Mode enabled:** inspects symbol outlines and exact AST slices before reading full files, runs chained read-only queries inside a pure-Rust JS sandbox (`code_exec` / `anvil code exec`), wraps external MCPs behind `anvil mcp --proxy`, guards against reading lockfiles/bundles whole, and compresses compiler/test output into bounded summaries.
- **Evidence-first verification:** combines deterministic AST checks, anti-test-tampering diff guards, reverse blast-radius analysis, architecture boundary/cycle rules, opt-in local **SonarQube** integration, and scoped execution of native typecheckers and test runners.

## Harness Layers (14 Crates)

### 1. Core & Operational Control (`anvil-core`)
Manages repository configuration (`.harness/config.json`), `.gitignore`-aware stack and tool detection, semantic diff classification (`docs`, `style`, `config`, `logic`, `contracts`, `UI`, `deps`), token-bounded output compression, content-addressed Tier 1 check caching (`blake3`), anti-test-tampering diff analysis (`no-test-tampering`), opt-in local **SonarQube** Web API & complexity checks, an always-on Tier 0 check that rejects added lines duplicating existing code (`anvil-allow(duplication): <reason>`), trajectory telemetry (`anvil stats --trajectories`), the **`N=3` Circuit Breaker** against blind retries, and the **Ratchet** engine for graduating recurring mistakes into deterministic rules (`--severity error|warn|info`, automatic `fp_checked` verification in `anvil ratchet test`, and human-approved promotion). A rule keeps why it exists (the first mistake seen), how to fix what it flags (`anvil ratchet log --fix`, shown with every finding) and when to look at it again (180 days after promotion): `anvil ratchet audit` lists the rules due for review with their hits from `anvil stats` and proposes retiring the ones that never fired, `anvil ratchet renew <id>` keeps one, and `anvil ratchet retire <id> --reason ...` moves it to `.harness/rules/retired/`, both decisions of the person.

### 2. AST & Tier 0 Rules (`anvil-ast`)
Embeds `tree-sitter` grammars in a single-pass parser pool (plus dedicated Vue/Svelte SFC and Godot 4 `.gd`/`.tscn`/`.gdshader` parsers) to extract symbols, line spans, call/import edges, HTTP routes, and template references while running sub-second deterministic Tier 0 checks: blocking unapproved escape hatches, deferred/narrative comments, strict-type violations (`any`, `dynamic`, `declare(strict_types=1)`), PHP/Laravel & Godot hygiene issues, swallowed errors in newly added code (empty `catch`, `.catch(() => {})`, `except: pass`, `Err(_) => {}`), pure barrel re-exports, root hygiene violations, and unverified permission assumptions.

Every rule (Tier 0, Godot, duplication, test tampering, Sonar complexity) accepts the same escape marker in a comment on or just above the flagged line: `anvil-allow(<rule>): <reason> [<ref>]`. The reason is required; the `[<ref>]` link (ticket, ADR, URL) is optional. `<rule>` may be the rule id, the id without `no-`, `all`, `comments`, or `no-escape-hatches`.

### 3. Code Graph & Tier 1 Impact (`anvil-graph`)
Maintains a parallel, incremental binary code graph (`postcard`) with native resolution across TSConfig, Angular, NestJS, Python, Kotlin/Gradle, Dart, Rust/Cargo, PHP PSR-4, Blade/Inertia/Livewire, Godot scenes/autoloads, and cross-stack HTTP routes. Powers reverse-BFS blast radius, upstream origin tracing, architecture boundary & circular-import checks, signature-only outlines, targeted symbol reads, and scoped Tier 1 typecheck and test execution (including native `node --test` alongside `vitest`/`jest` and language-native runners). The graph stays current without a rebuild: a file edited through the agent's file tools is re-indexed by the `PostToolUse` hook, and the MCP server and `anvil search` re-index the files whose size or modification time changed (shell edits, `git pull`, formatters) before they answer. It indexes what the repository's ignore files allow: `.gitignore`, `.ignore`, and `.git/info/exclude` apply even in a folder that is not a git repository, hidden paths such as `.env` and generated or third-party folders (`node_modules`, `dist` next to a manifest, `vendor`, ...) are skipped, and the same rules hold for a single edited file.

### 4. Persistent Memory (`anvil-memory`)
Combines local SQLite FTS5 indexing with Git-friendly JSONL chunks (`.harness/memory/chunks/`) using progressive disclosure (*search → timeline → get*), automatic secret redaction, and staleness detection tied to the live code graph.

Memory reaches the agent without being asked for. `SessionStart` lists recent records as `[kind] title (key)` with how to open one (`mem_get <key>`). Reading or editing a file adds the records linked to it, once per session. Each prompt gets the memories that match it (prompt assist `memory` mode, the default). Closing a task (`task_done` / `anvil tasks done`) saves a `session` work record, `session:task:<id>@<author>` (`session:task:<id>` when tasks are shared), with the summary, the evidence, and the files it touched. Lessons stay a deliberate act: the agent is reminded to `mem_save` the decisions, root causes, and constraints worth keeping.

Memory has two scopes. Repository memory (the default) is shared with the team through the chunks. Global memory (`mem_save` with `scope: "global"`, `anvil mem save --global`) lives in `~/.anvil/memory`, is never committed, and holds what every repository on the machine should know: a tool or MCP server installed in one session (MCP Toolbox for Databases, say), where a runtime lives, the user's preferences. Every read (search, timeline, get, session start, prompts) covers both scopes and marks global hits.

A memory can carry the lines of source it rests on (`quotes: [{file, text}]` in `mem_save`, `--quote FILE::TEXT` on the CLI). Reading it checks them: once a quoted text is no longer in its file, the memory comes back marked stale with the reason, so a wrong or planted memory cannot outlive the code it claims to describe. Forgetting one (`anvil mem forget <key> --reason "..."`) leaves a tombstone in `.harness/memory/tombstones.jsonl`, shared through Git, and every sync applies it: a copy still sitting in a teammate's chunks or an older branch does not bring the memory back, while saving the topic again later does.

Links work the same way: a memory whose linked file or symbol is gone reads as stale, one whose file was edited waits for verification until someone saves it again, and files the graph does not index (manifests, workflows, documents) are judged by whether they exist. `anvil mem review` lists the decisions, gotchas and domain facts worth another look: evidence that is gone, linked files committed to since the memory was saved (its own commit does not count), pairs that share much of their wording, and memories linked to nothing. It changes nothing; the `memory-hygiene` skill says how to settle each one.

### 5. Sandboxed Code Mode (`anvil-codemode`)
Embeds a pure-Rust JavaScript engine (`boa_engine`) enabling agents and CLI users to batch, filter, and transform multiple read-only Anvil MCP calls in a single round-trip (`code_exec`, `anvil code exec`), or compress external stdio MCP servers via `anvil mcp --proxy` (`proxy_search` + `proxy_exec` with mutation guards and secret redaction). A tool counts as mutating from its MCP annotations when the upstream server sends them (`readOnlyHint`, `destructiveHint`), else from its name; mutating tools need `allow_mutations` for that server in `.harness/mcp-proxy.json`. Scripts stop at `timeout_ms` even in pure computation, and the `anvil` bridge globals are read-only.

### 6. Tier 2 Verification (`anvil-deps` & `anvil-qa`)
- **Dependency Auditing (`anvil-deps`):** audits npm, PyPI, pub.dev, Maven, Cargo, and Composer/Packagist manifests for deprecated, abandoned, >24-month stale packages, and **OSV.dev** vulnerabilities with TTL caching.
- **Hybrid Visual QA (`anvil-qa`):** pairs programmatic Web DOM and Mobile view-tree checks (Playwright, Chrome DevTools, ADB/`uiautomator`, `logcat`, Roborazzi, and headless Godot GUT/render QA) with before/after visual verification.

### 7. Conflict-Free Task Ledger & Feature Lists (`anvil-tasks`)
Tracks tasks with short sequential codes (`T-001`, `T-002`, ...; a new code skips numbers already used in other worktrees and on recent local and remote-tracking branches, and if two unfetched branches still pick the same code the merge driver stops with a conflict instead of fusing them) or 1-level grouped directories (`.harness/tasks/<group>/<ID>/` via `--group`/`--flat` or `--id F039`), immutable per-author ULID entries, and crash-safe per-task `progress.md` checkpoints. Root `tasks.json` is kept as a compact v2 index pointing to `.harness/tasks/<ID>/progress.md` (without duplicating `entries` or `files_touched`), backed by a Git merge driver (`anvil tasks merge-driver`); the ledger is local to each clone unless `share.tasks` is set (see [Quick Start](#quick-start)). Also supports strictly single-task execution and interruption recovery (`anvil tasks start|update|done|resume`, `SessionStart` Resume Briefs), decomposing monolithic `feature_list.json` requirement lists (`anvil tasks import` with native OS / arrow-key TUI file browser), verifying `verify` commands (`anvil tasks verify --record`; a task that has one closes only on a pass whose files have not changed since, or with `evidence` stated on closing), exporting snapshots (`anvil tasks export`), migrating legacy IDs (`anvil tasks migrate-ids`), and full MCP lifecycle tools (`task_start`, `task_update`, `task_done`, `task_resume`, `task_list`, `task_get`).

### 8. Adapters, MCP Server & CLI (`anvil-adapters`, `anvil-mcp`, `anvil-cli`)
- **Thin Adapters (`anvil-adapters`):** translate lifecycle hooks (`SessionStart`, `UserPromptSubmit`, `PreInvocation`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `Stop`, and Claude Code's `PreSkillShellCommand` and `Interrupt`), **Security Guard**, **Token Guard**, **Availability Guard** (gracefully skips `anvil:managed` blocks when `anvil` is absent from `PATH`), and synced configs/rules for Antigravity, Claude Code, Cursor, Windsurf, and Codex (including thin-umbrella multi-repo routing).
- **Unified MCP Server (`anvil-mcp`):** exposes 29 code-graph, search, memory, task, review, verification (`check`), and Code Mode tools over `stdio` JSON-RPC 2.0, plus `--proxy` gateway mode. It speaks both protocol eras: the `initialize` handshake (2024-11-05 to 2025-11-25) and the stateless 2026-07-28 revision (`server/discover`, the version and capabilities in each request's `_meta`, cache hints on `tools/list`). A client that declares the tasks extension gets `check` as a background task it polls with `tasks/get`, so the agent keeps working while `anvil check` runs.
- **CLI & Daemon (`anvil-cli`):** provides interactive arrow-key Clack-style TUI initialization (`anvil init`), Git ref snapshots (`anvil checkpoint`), isolated agent worktrees (`anvil worktree`), spec contracts (`anvil spec`), opt-in SonarQube commands (`anvil sonar`), a Claude Code orchestrator/executor model pair (`anvil orchestrator`), diagnostics (`anvil doctor`, `anvil doctor --security`), harness evals (`anvil eval`), unattended loops (`anvil loop`), pinned constraints (`anvil pin`), machine prerequisites (`anvil prereqs`, crate `anvil-prereqs`), and an optional resident TCP daemon.

### 9. Living Docs (`anvil-docs`)
Keeps project documentation as Open Knowledge Format bundles under `.harness/docs/<project>/`: Markdown concepts with YAML frontmatter that are discovered, validated, searched (the docs step of the graph -> docs -> code search cascade), and checked for drift against the code they describe.

### 10. Prerequisites & Readiness (`anvil-prereqs`)
Detects what a project needs on a machine from its own files (toolchains and versions, env files, MCP servers, secret hygiene) and checks it against the host; `anvil prereqs` and the session-start readiness check are built on it.

### 11. Hook & Guard Evaluation (`anvil-hooks`)
The pure logic behind the agent hooks, kept apart from CLI and IO: the shell command lexer and expander with its destructive, cloud, infra, container, secret, and worktree rules, the Security Guard, the orchestrator/executor role rules, and the helpers that read hook payloads. `anvil-cli` wires it into `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse` (and Claude Code's `PostToolUseFailure`, so a failed command reaches the circuit breaker), and `Stop`.

## Install

From source (needs a Rust toolchain; builds the release binary and copies it to `~/.cargo/bin`, or `~/.local/bin` when that does not exist):

```bash
scripts/install.sh                 # Linux and macOS
cargo install --path crates/anvil-cli   # alternative on any platform
```

```powershell
scripts/install.ps1                # Windows: installs to ~\.cargo\bin or %LOCALAPPDATA%\anvil\bin
```

From a GitHub release (no Rust toolchain needed; verifies the published SHA-256 checksum before installing):

```bash
scripts/install.sh --from-release                      # latest release
scripts/install.sh --from-release --version v0.1.0     # a specific tag
```

```powershell
scripts/install.ps1 -FromRelease                       # latest release
scripts/install.ps1 -FromRelease -Version v0.1.0       # a specific tag
```

Both release modes use `gh release download`, so run `gh auth login` first while the repository is private. `install.sh` falls back to `curl` when `gh` is missing, which only works for public repositories. Set `ANVIL_REPO=owner/name` to install from a fork, and use `--install-dir` / `-InstallDir` to change the destination.

On Windows the installer stops the daemon and renames a running `anvil.exe` to `anvil.exe.old` before copying the new one. An `anvil mcp` server that is already running keeps the old version until its client restarts it.

### Updates

`anvil update` installs the latest GitHub release in place of the running binary: it downloads the archive for this platform, checks its published SHA-256, makes sure the new binary starts and reports the new version, and only then swaps it in (the old one is moved aside and removed later). `anvil update --check` only reports whether a newer release exists.

Once a day the `SessionStart` hook starts a background check, and the next session says when a newer release exists (`notify`, the default). `anvil update --mode auto` also installs it unasked, `--mode off` stops checking (stored in `~/.anvil/config.json` for every project). Development builds under cargo's `target/` folder are never replaced, and `CI` or `ANVIL_NO_UPDATE` turns the automatic check off.

### Reporting Anvil defects (auto-issue)

When Anvil itself misbehaves (a rule flags valid code, a guard blocks a legitimate step, a crash, a misleading message), the agent reports it with the MCP tool `issue_report` (CLI `anvil issue report`) instead of working around it silently. Reports wait in `~/.anvil/issues/pending/`, already sanitized: absolute paths, the project's and its parent folder's names, e-mail addresses and secrets are removed, because the issue repository is public. The next session tells you how many wait: read them with `anvil issue list` or `anvil issue send --dry-run`, and `anvil issue send` files them on `reactive-end/anvil` with the account `gh` is signed in with, labelled `auto-report`; a defect already filed (same report id) gets a comment instead of a second issue, and at most 5 are filed a day.

`anvil issue mode confirm|auto|off` chooses what happens (stored in `~/.anvil/config.json`): `confirm` (the default) keeps them until you send them, `auto` files them in the background when the agent's turn ends and lists them, with links, in the next session. `CI` or `ANVIL_NO_ISSUES` stops the automatic filing.

Release targets (archives are named `anvil-<tag>-<target>.zip` on Windows and `.tar.gz` elsewhere, each with a `.sha256` file and a build attestation: `gh attestation verify <archive> --repo reactive-end/anvil` proves this repository's workflow built it):

| Platform | Targets |
|----------|---------|
| Windows | `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` |
| Linux | `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl` (static, used by `install.sh`), `aarch64-unknown-linux-gnu` |
| macOS | `aarch64-apple-darwin`, `x86_64-apple-darwin` |

Pushing a `v*` tag publishes the release. Running the workflow manually (`workflow_dispatch`) builds every target as a dry run and keeps the archives as workflow artifacts only.

## Quick Start

```bash
# Interactive setup (single repo, monorepo, or thin-umbrella multi-repo + opt-in SonarQube)
anvil init

# Verify changes (Tier 0 AST + Tier 1 blast-radius/typecheck/tests + Tier 2 QA/deps)
anvil check
anvil check --base origin/main      # everything the branch changed, committed or not: for CI
anvil check --against-base          # run the tests that fail on the code before the change too

# What a change reaches, where a value comes from, and a short diff
anvil impact src/api.ts --typecheck
anvil impact --origin parseConfig
anvil diff

# Crash-safe task lifecycle & feature_list.json import
anvil tasks import
anvil tasks start <ID|title> --verify "cargo test -p api"   # the command `anvil tasks verify <ID> --record` runs
anvil tasks resume

# Query the codebase in one sandboxed JS call via Code Mode
anvil code exec "return anvil.graph_query({ term: 'init', limit: 5 });"

# Claude Code: pair a planning model with a cheaper execution model (model + effort each)
anvil orchestrator setup
anvil orchestrator on               # enforce roles: the orchestrator judges, executors write within SCOPE
anvil orchestrator tools            # choose which of your MCP servers executors load (or --add postgres,chrome-devtools)
anvil agy models                    # Antigravity models an executor can use (agy:<id>), when the agy CLI is installed

# Band above the Claude Code prompt: safe-mode padlock, orchestrator switch, executor model and effort, replies selector
anvil plugin install

# Let the agent work without Anvil's questions (or press the band's padlock); back with `anvil safe-mode on`
anvil safe-mode off

# Brief replies in every project: the answer first, no preamble or recaps (or the band's Replies selector)
anvil brief on

# Record problems review finds after `anvil check` was green; `anvil stats` reports the escape rate per category
anvil review log "unchecked input" --category error-handling --severity high --file src/a.rs:10
anvil review list --since 7

# Constraints every new or compacted session hears again
anvil pin add "do not touch the billing module"

# Unattended loop: run an agent toward a goal until a check passes, within budgets
anvil loop init fix-api --goal "make the api tests pass" --done-when "cargo test -p api" --verifier "anvil check"
anvil loop run fix-api               # anvil loop stop fix-api is the kill switch

# Evals of the harness itself: guards both ways and the context Anvil injects, against a baseline
anvil eval run

# Deprecated, stale or vulnerable packages; a brief for a subagent; the breaker after 3 identical failures; the graph daemon
anvil deps --all
anvil context pack --help
anvil circuit status                # `anvil circuit reset` once the cause is known
anvil daemon status

# Optional local SonarQube status & repo health check
anvil sonar status
anvil doctor
anvil doctor --security             # the ten agent security mechanisms + attack probes through the guard
```

**What `anvil check` answers.** `PASS` (exit 0), a failure (exit 1), or `NOT VERIFIED` (exit 1): nothing failed, but a typechecker or test runner the project declares could not run, `tsc` without `node_modules` for instance. It names the missing tools; install them, or accept the change without them with `--allow-unverified`. A `PASS` where no typechecker or test covers the change says "Tier 0 rules only", and source files over 2 MB, which Tier 0 does not analyse, are listed.

**Failed tests are told apart.** When Tier 1 tests fail, the check runs the failing files again one by one (up to eight) and says which ones fail on their own and which pass on the same code, so are unstable. An unstable file still fails the check the first time; once the local history (`.harness/.state/test_history.json`) shows that it both passed and failed on some earlier code, a pass on the second run counts and the output says so. `--against-base` also runs the failing files in a temporary checkout of the code before the change (`HEAD`, or where the branch left `--base`) and reports "passes there: this change breaks it", "already fails there, with the same error" or "is new in this change". That only informs: a file that failed before still fails the check, because an installed package may lead the old checkout back to the new code.

**Run it in CI too.** A plain `anvil check` judges the uncommitted change, so in a CI job, where everything is committed, it has nothing to look at and says so. `anvil check --base <ref>` judges everything since the branch left `<ref>`: files, added lines, weakened tests and stale docs. Hooks are not enough on their own: Claude Code project threads in the cloud do not load a repository's hooks, `/ship` commits skip its Git hooks, and a teammate may not have Anvil installed. The job needs the history up to the base; without it the check fails instead of passing. When the change edits what judges it (`.harness/config.json`, `.harness/rules/`, `.github/`, linter settings), the check names those files so a person reviews them; list them in `CODEOWNERS` as well.

```yaml
# .github/workflows/anvil.yml
on: pull_request
jobs:
  anvil:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with: { fetch-depth: 0 }
      # install the project's own toolchain and dependencies here
      - env: { GH_TOKEN: "${{ github.token }}" }
        run: |
          gh release download --repo reactive-end/anvil --pattern '*x86_64-unknown-linux-musl.tar.gz*' --dir /tmp/anvil
          cd /tmp/anvil && sha256sum -c ./*.sha256 && tar -xzf ./*.tar.gz && sudo install anvil /usr/local/bin/
      - env: { BASE_REF: "${{ github.base_ref }}" }
        run: anvil check --base "origin/${BASE_REF}"
```

**Which tools get wired.** `anvil init` and `anvil sync` take `--adapter auto|all|claude|antigravity|cursor|windsurf|codex` (default `auto`; `ANVIL_ADAPTER` sets it too). The choice is stored in `.harness/config.json` and kept by later syncs until another `--adapter` is given. `auto` reads the repository: `.claude/`, `CLAUDE.md`, or `.mcp.json` means Claude Code; `.cursor/`, `.windsurf/`, or `.codex/` their tools; `.agents/` or an `AGENTS.md` without those means Antigravity, except when Claude Code is in use on the machine (the command runs inside Claude Code or the terminal of its IDE extension, which set `CLAUDECODE=1`, or `~/.claude`, the `claude` CLI, or the VS Code extension is present): then both are wired, since `AGENTS.md` is read by many tools and Claude Code reads none of Antigravity's files (`.agents/hooks.json`, `.agents/mcp_config.json`). `init` prints the choice and why (`note: adapters: all (...)`). A repository already wired without Claude Code is flagged by `anvil sync` when it runs inside Claude Code and by `anvil doctor` as a warning; `anvil sync --adapter all` fixes it.

**Skills and tasks stay local.** The skills `anvil sync` writes into each adapter's folder (`visual-qa`, `living-docs` and the other built-ins, copies of `.harness/skills/`, and the orchestrator's `orchestrate` skill and agents) and the task ledger (`.harness/tasks/`, `tasks.json`) are generated in every clone, so they are not committed: `anvil sync` lists them in a managed `# anvil:local:start` ... `# anvil:local:end` block of `.gitignore` and stops tracking those a repository already committed (`git rm --cached`; the files stay on disk and the agent keeps reading them; commit that change once). A teammate's fresh clone gets its skills at its first session start, and each person keeps their own tasks, so task branches and `tasks.json` never conflict. Skills you write go in `.harness/skills/`, which stays shared. The block also lists `.claude/settings.local.json`, which is per person (Anvil writes its MCP approval and the default agent there). To commit either group as before, set `"share": { "skills": true }` or `"share": { "tasks": true }` in `.harness/config.json` and run `anvil sync`.

`anvil doctor` fails when a synced agent instruction (the managed block of `CLAUDE.md` or `AGENTS.md`, or a built-in skill) is missing or differs from what the installed anvil ships, and `SessionStart` tells the agent the same, so nobody works from rules a newer version replaced. `anvil sync` fixes both.

## Prerequisites

`anvil prereqs` answers "does this machine have everything the project needs?" from the files the project already has, so a hand-written `init.sh` can no longer drift from `engines.node`, `requires-python` or the Gradle daemon JVM.

```bash
anvil prereqs detect [--write]     # what the project files ask for; --write stores it in .harness/config.json
anvil prereqs check [--json] [--subrepo NAME]   # table of checks; exit 1 when a required item fails
anvil prereqs script [--out DIR]   # writes init.sh and init.ps1, thin wrappers around the check
anvil doctor --prereqs             # the same check inside doctor (plain doctor shows a one-line summary)
```

`anvil init` stores the detection in the `prerequisites` section of `.harness/config.json`; `detect --write` refreshes it. Per repo and per subrepo it reads `package.json` (`engines`, `packageManager`, `volta`), `.nvmrc`, `.node-version`, `.tool-versions`, `mise.toml`, lockfiles, `.npmrc` (`legacy-peer-deps`), `pyproject.toml` (`requires-python`, uv, Poetry, `.venv`), `Cargo.toml` (`rust-version`), `go.mod`, Gradle (`gradle-daemon-jvm.properties`, `jvmToolchain`; `JAVA_HOME` must match), Android and iOS markers (SDK, `adb`, Xcode and CocoaPods on macOS only), `pubspec.yaml`, `composer.json`, Terraform (`required_version` and the CI `terraform_version` pin; inside WSL on Windows), Docker Compose (with the DB clients behind it), `sonar-project.properties` (`sonar-scanner` and its env names), `.github/` (`gh`), Karma, Playwright and `.mcp.json` (Chrome), and always `git` and `anvil`.

A check reports `ok`, `missing`, `wrong_version` or `warning` per item, with the version found, the constraint, where it came from and an install hint. Besides tools it checks:

- **Env files:** every key of `.env.example` must exist in `.env` (BOM and CRLF tolerated). Only key names are ever printed, never values.
- **MCP servers in `.mcp.json`:** the command resolves on `PATH` (or the absolute path exists); a path inside another user's profile is flagged; archived packages such as `@modelcontextprotocol/server-postgres` (archived 2025-05, unpatched) and `server-github` are flagged with a replacement; inline credentials in args or env are flagged by scheme and host only.
- **Secret hygiene scan (warnings):** `scheme://user:password@host` connection strings in `.mcp.json`, `.cursor/mcp.json`, `.vscode/mcp.json`, `.claude/settings*.json`, `.agents/*.json`, `.mimocode/*.json` and files under `scripts/` and `harness/` (up to 512 KB). Output is `file:line` and `scheme://host`; the password is never printed.

Only required items that are missing or outdated make `check` exit 1; warnings never do. Overrides live next to the detected set and survive `detect --write`:

```json
{ "prerequisites": {
    "extra_tools": [{ "name": "psql", "version": ">=16", "required": false, "hint": "brew install libpq" }],
    "ignore": ["gh"],
    "custom": [{ "name": "db reachable", "command": "pg_isready -h localhost", "hint": "docker compose up -d" }]
} }
```

Custom checks run through the shell under a timeout; exit 0 means ok. In a monorepo every entry carries its `subrepo`, so one flat list in `prerequisites` covers all of them.

**Checked before work starts.** Every session start runs the same check (cached for ten minutes, or until `.harness/config.json` changes) and, when something required is missing, tells the agent what and how to fix it before it changes code. Two needs come from the repository itself rather than from `prerequisites`: a project whose dependencies use a database (a driver such as `pg`, `mysql2`, `better-sqlite3`, `psycopg`, or an ORM such as TypeORM, Prisma, Laravel, SQLAlchemy, Diesel) needs MCP Toolbox (the binary, the `db.config` tools file, and the `anvil-db` MCP server, see API QA below); an embedded SQLite driver only counts when the project is also a server (Express, NestJS, FastAPI, Flask, Django, Laravel, Axum, Actix, Gin, ...), so a library or CLI that keeps its own state in SQLite needs nothing, and a repository or subrepo with Sonar enabled needs a local scanner (`sonar` / `sonar-scanner` or `SONAR_SCANNER_BIN`) and a SonarQube server answering at `sonar.host_url` (default `http://localhost:9000`); a missing `SONAR_TOKEN` is a warning. `anvil prereqs check` and `anvil doctor` list these items too.

`anvil prereqs script` writes `init.sh` and `init.ps1` to the repository root and adds them (and `init.cmd`) to the root-hygiene allowlist. They check that `anvil` is on `PATH` (otherwise they print the install commands from the Install section above), run `anvil prereqs check "$@"` and exit with its code, so `./init.sh --json` and `.\init.ps1 --subrepo api` work.

## Architecture Presets

`anvil init` can record which architecture a project follows. Each style is a preset that is (a) expanded into import rules `anvil check` verifies and (b) stated to the agents. The rules are generated when checks run; they are never written into `boundaries`, which stay yours.

```bash
anvil architecture detect                       # suggest a style from the folder names (changes nothing)
anvil architecture set hexagonal [--subrepo NAME] [--source-root DIR]
anvil architecture show [--json]                # style per repo/subrepo, generated rules, agent guidance
anvil architecture check [--json]               # the whole repo, not just the diff; exit 1 on a violation
anvil init --architecture hexagonal             # or: auto (default), none, clean, layered, feature-sliced, modular-monolith, event-driven
anvil sync                                      # writes one Architecture line per style into CLAUDE.md, AGENTS.md, Codex, Cursor, Windsurf
```

`check` prints `file:line -> target`, the rule name and the reason that teaches the fix. `anvil check` (Tier 1) applies the same rules to the changed files, and SessionStart gives the agent the same `Architecture:` line. In orchestrator mode `show`, `detect` and `check` are readable by both roles; `set` is a writer (executors only).

```json
{ "architecture": {
    "style": "hexagonal", "source_root": "src", "modules": ["orders", "customers"], "strict_framework": false,
    "subrepos": { "orders-api": { "style": "hexagonal" }, "web": { "style": "feature-sliced" } }
} }
```

`style` is `none` (default), `hexagonal`, `clean`, `layered`, `feature-sliced`, `modular-monolith` or `event-driven`. `source_root` (default `src`) anchors every rule; under a subrepo it is relative to the subrepo path. `modules` limits module isolation to those directories (default: every directory under the source root, or under `<source_root>/modules` when that exists). `strict_framework` (hexagonal) also forbids `@nestjs/*` in `application/`. Per-subrepo choices live in `architecture.subrepos`, keyed by subrepo name, so stack detection (which rebuilds `subrepos`) never wipes them. Generated rule names start with `arch:<style>:` (subrepo rules end in `@<subrepo>`) and show up as `boundary:arch:...` in `anvil check`.

| Style | What is enforced |
| --- | --- |
| `hexagonal` | `domain/` imports no `application/`, no infrastructure folder (`infrastructure`, `infraestructure`, `infra`, `adapters`, `persistence`) and no delivery folder (`controller(s)`, `presentation`, `api`, `http`, `web`, `graphql`). `application/` imports no infrastructure or delivery. Infrastructure imports no delivery. `domain/` imports no `@nestjs/*`, `typeorm`, `@prisma/*`, `mongoose`, `sequelize`, `express`, `fastify`, `class-validator`, `class-transformer`, `axios`, `pg`, `mysql2`, `redis`, `ioredis`. `application/` imports no `typeorm`, `@prisma/*`, `mongoose`, `sequelize`, `express`, `fastify`, `axios`, `pg` (`@nestjs/common` stays allowed for `@Injectable`/`@Inject`). A module reaches another only through its `domain/`, `application/`, `*.module.*` or `index.*` (shared kernels such as `shared/` and `common/` are exempt, as under `modular-monolith`). |
| `clean` | Rings `entities\|domain` <- `use-cases\|usecases\|application` <- `adapters\|interface-adapters\|controllers\|presenters\|gateways` <- `frameworks\|infrastructure\|drivers\|main`; an inner ring never imports an outer one. |
| `layered` | `repository\|repositories\|dao\|models` import no `service(s)`, `controller(s)` or `routes`; `service(s)` import no `controller(s)` or `routes`. |
| `feature-sliced` | `app > processes > pages > widgets > features > entities > shared`: a layer never imports a higher one, and slices of one layer (`features/a`, `features/b`) never import each other. |
| `modular-monolith` | Modules (`<source_root>/modules/*`, else `<source_root>/*`) import each other only through `index.*`, `*.module.*`, `public/**` or `api/**`. `shared`, `common`, `core`, `config`, `utils`, `lib(s)` and `kernel` are shared kernels: they may be imported freely and are not themselves checked (they hold app-wide wiring such as the database config). |
| `event-driven` | Files in `handlers/`, `consumers/` and `subscribers/` do not import another context's internals (only its public API or `events/`, `contracts/`, `*.event.*`). The guidance matters most here: publish and consume through the event bus, keep handlers idempotent, never call another context directly. |

How the rules are checked: besides resolved file imports, generated rules look at imports the graph could not resolve to a file (packages). The package name is taken from the specifier (`typeorm/repository` is `typeorm`, `@nestjs/common/decorators` is `@nestjs/common`); relative and alias paths (`./x`, `@/x`, `~/x`) are never packages. Package rules apply to TypeScript, JavaScript, Vue and Svelte files. Spec and test files (`*.spec.*`, `*.test.*`, `__tests__/`, `test/`, `tests/`, `e2e/`) are not held to the rules, and files outside any module (such as `src/app.module.ts`, the composition root) may import anything. User `boundaries` keep their own glob semantics (`*` within a segment, `**` across segments) unchanged.

`anvil init --architecture auto` detects a style from the folders under the source root (most modules with `domain` + `application` + an infrastructure folder: hexagonal; `entities` + `use-cases`: clean; `features` + `entities` + `shared`: feature-sliced; `controllers` + `services` + `repositories`: layered) and prints it with a confidence note. In an interactive terminal `anvil init` always asks, even in an empty folder: you pick one of the presets or `none` from a select prompt that defaults to the detected style, else `none` (per subrepo in a monorepo), and for an empty project the rules apply once code exists under `src`; without a prompt it only suggests, because enforcing a guessed style could fail builds unexpectedly.

## Code Search

`anvil grep <pattern> [paths]...` and the MCP `grep` tool search the repository with ripgrep's own crates (`ignore`, `grep-regex`, `grep-searcher`). Nested `.gitignore` and `.ignore` files, negations, and global git excludes are honoured, binaries and files over 512 KB are skipped, and hidden files are skipped unless `--hidden` is passed (`.github/`, `.claude/`, and `.agents/` are always searched, and so are `.harness/docs/`, `.harness/rules/`, `.harness/skills/`, and `.harness/config.json`; the `.harness/` ledgers `tasks/`, `memory/`, and `candidates/` and the runtime `.state/` and `.worktrees/` are never searched). Lockfiles, minified bundles, and generated directories stay out, as in the other Anvil commands.

Results are grouped by file in a token budget (`--max-tokens`, `--max-matches`, `--max-per-file`), and the footer reports the exact totals even when the listing is cut. When a code graph exists (`anvil graph build`), every match shows its enclosing symbol, for example `42: return find_user(id)  [fn handle_request]`. Flags: `-i`, `-s/--case-sensitive` (smart case is the default), `-F`, `-w`, `-g <glob>` (repeatable), `-C <n>`, `-l`, `--hidden`, `--json`, `--backend`. Exit status is 0 with matches, 1 without, and 2 on error.

The engine is chosen with `search.backend` in `.harness/config.json` (`--backend` overrides it per call):

```json
{ "search": { "backend": "auto" } }
```

- `builtin`: the engine described above.
- `tgrep`: use [Microsoft tgrep](https://github.com/microsoft/tgrep) (trigram index, ripgrep-compatible `--json`). Anvil applies its own noise filter, caps, and budget to the results. When `tgrep` is missing or fails, the built-in engine answers and the report carries a note.
- `auto` (default): use `tgrep` only when it is on `PATH`, `<repo>/.tgrep/` exists, and `tgrep status` reports a running server with an active file watcher for the repository, so results are fresh. Otherwise the built-in engine runs.

Anvil never builds a `.tgrep/` index or starts `tgrep serve`; run `tgrep serve` yourself on large repositories to get indexed search. Without a running server, `tgrep` results can lag file changes. Both backends apply the same hidden-file rules.

## Search Cascade

Every lookup follows one order: **code graph -> living docs -> code**. Reading a symbol from the graph or a concept from `.harness/docs/` costs a fraction of grepping files, so grep comes last.

- `anvil search <query> [--code] [--limit N] [--max-tokens N] [--json]` and the MCP tool `search` ("Start here: looks the query up in the code graph, then the living docs, then the code (grep) only if needed.") run the cascade and print one block per stage: up to 8 graph hits (symbol or file, `file:line`), up to 5 docs hits (concept id, path, snippet), and grouped code matches with their enclosing symbols. The header names the stage that answered and the last line suggests the next step (`graph_read_symbol <id>`, `Read .harness/docs/...`, or a narrower `grep`).
- The code stage runs only when graph and docs together return fewer than 3 hits, when `--code` / `"code": true` forces it, or when the query is clearly literal text (quoted, or containing punctuation such as `(`, `=`, or `\` that symbol search cannot match). The three sections share one token budget (`--max-tokens`, default 1200). A missing graph or docs bundle is a one-line note in its section, never an error; the cascade never builds a graph.
- The MCP server states the order in the `instructions` it returns on `initialize`.
- The MCP server also publishes Anvil's skills (`skills/list`, `skills/get`, and `skill://anvil/<name>/SKILL.md` through `resources/read`, the MCP skills extension), so an agent that connects to it in a repository without `anvil sync` gets the same workflows. Skills already synced to `.claude/skills`, `.agents/skills` or `.cursor/skills` are left out of the lists, so nobody sees them twice.

**Once per subject.** The `PreToolUse` hook answers every code search for words the agent has not looked up yet this turn (the main thread and every subagent count separately) with a denial that quotes the graph and docs results for the searched pattern (about 600 tokens) and says "Graph and docs were checked first; repeat the search if you still need the code." The repeat goes through, and so does any later search whose words were looked up: `search "format"` covers a grep for `formatDate`, but not one for `parseCsv`. Code searches are the `Grep`, `Glob`, `grep_search`, and `find_by_name` tools, the MCP `grep` tool, and `rg`, `grep`, `egrep`, `fgrep`, `findstr`, `Select-String`, `ag`, `ack`, `git grep`, `tgrep`, or `anvil grep` in the shell, when they search inside the repository. Never blocked: piped filters such as `cmd | grep x`, searches of paths outside the repository, searches of files the agent names (`grep -n foo src/a.ts`), sentence-like text such as an error message (three or more words, none shaped like an identifier), and a sweep for two or more exact names (`rg 'mark_paid|update_order'`), whose uses the graph would only give one name at a time. A result counts as an answer only when it carries one of the searched words and, for the graph, lies in the searched folders, so a search the graph cannot answer runs at once. Words count as looked up when the agent passed them to `search`, a `graph_*` tool, `context_pack`, or a `code_exec` script that reads the graph, or to `anvil search|graph|docs search|context`; reading a file under `.harness/docs/` or outlining the whole repository covers every search. A new user prompt clears them. Nothing happens when there is neither a graph nor a docs bundle, or when graph and docs have no hit for the pattern. Before answering, the cascade re-indexes the files whose size or modification time changed (edits through the shell, `git pull`, formatters), so the quoted results match the code on disk.

The MCP server marks `search`, `graph_read_symbol`, and `graph_outline` with `_meta: {"anthropic/alwaysLoad": true}`, so Claude Code loads them upfront instead of deferring them behind its tool search: they are as close at hand as `Grep`.

`search.cascade` in `.harness/config.json` sets the behaviour:

```json
{ "search": { "cascade": "enforce" } }
```

- `enforce` (default): deny a code search for words not looked up yet, as described above.
- `advise`: never block; queue a one-line advisory with the top graph or docs hit, delivered with the next tool result.
- `off`: do not interfere with code searches.

## Project Isolation

A session works on its own repository only. The `PreToolUse` isolation guard checks every path a tool call reaches: the file tools (`Read`, `Write`, `Edit`, `Grep`, `Glob`, and Antigravity's), filesystem MCP servers, and the operands of shell commands that read, list, search, copy, change into, or run a path (`cat`, `ls`, `grep`, `cd`, `cp`, `git -C`, `node`, ...), and everything one writes: `rm`, `touch`, `mkdir`, `tee`, `git clone`, `curl -o`, redirections. Each path is resolved in the folder its command runs in, so a `cd` earlier in the line counts. A path outside the project boundary asks the user, or is refused while safe mode is off (Anvil then never asks): `Isolation: <path> is outside this project`. Inside the boundary: the repository, the OS temporary folder (and `/tmp` and `/var/tmp`), Claude Code's own folder `~/.claude` (except the memories of other projects under `~/.claude/projects/`), toolchains and package caches (`~/.cargo`, `~/.gradle`, `~/.m2`, `~/.npm`, ...), system folders, home dotfiles such as `~/.gitconfig`, the folders Claude Code was given with `permissions.additionalDirectories`, and the folders the user lists:

```json
{ "isolation": { "mode": "ask", "allow": ["../shared-ui", "~/design-tokens"] } }
```

`mode` is `ask` (default), `deny` (always refuse), or `off`. `.harness/config.json` is protected by the security guard, so only the user widens the boundary.

The global memory (`~/.anvil/memory`) is isolated the same way: read from a repository, it leaves out records that name repository files or a folder of another project, so one project's memories never lead a session into another. A `mem_save` with `scope: global` (`anvil mem save --global`) that names repository files or another project's folder is saved to the repository instead, with a note; the global memory keeps facts about the machine and the person.

## Commit Intent

Checks judge the code a commit adds; nothing looked at the files it quietly drops. A `test(...)` commit in this repository once took 655 files with it, left in the index by an earlier command, and every check passed. Anvil now compares what a commit removes with what its message says. A commit has to state how many files it removes when it

- removes 20 files or more (`commit_intent.mass_deletions`), or
- stops tracking 5 or more that are still on disk without changing a `.gitignore` in the same commit.

Otherwise it is stopped, with the count, the folders, and both ways out: unstage the files, or state the number in the message (`Removes: 655 files`, or `drop 655 generated files` in any language). Moved and renamed files do not count, and merges, reverts, cherry-picks, and rebases pass, since their deletions belong to other commits.

It runs in two places. The `commit-msg` git hook sees the final index and message, from a person or an agent; `anvil init --git-hooks` and `anvil hook install-git` install it next to `pre-commit`, and `anvil sync` adds it where `pre-commit` is already installed. Without that hook, `PreToolUse` judges an agent's `git commit` before it runs, counting what `git add -A` or `commit -a` in the same command would stage; a command that rewrites the index first (`git reset`, `git restore --staged`, `git rm`) or commits only named paths passes there. To turn it off: `"commit_intent": { "enabled": false }` in `.harness/config.json`.

## Living Docs (OKF)

`anvil docs` keeps project documentation next to the code as an [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format) (v0.3) bundle: Markdown concepts with YAML frontmatter under `.harness/docs/<project>/` (one bundle per project; a monorepo gets one per `subrepos` entry, a single repository uses `docs.project` or its folder name). The bundles follow the format the OKF reference tooling writes, so its validator and index generator (`okf_validate.py`, `okf_index.py`) accept them unchanged: every directory gets a generated `index.md` (`# <type>` and `# Subdirectories` sections, `* [title](link) - description` entries, sorted by title), the root one carrying only `okf_version` in its frontmatter; `log.md` has `* **Creation|Update|Verification**: ...` entries under `## YYYY-MM-DD` headings, newest first, each listed once a day; concept bodies use top-level sections with the title only in the frontmatter; and each concept's code paths are recorded as `sources` (relative to the concept file, with the date git last changed them) for provenance and footnote attribution. Both reserved files are regenerated by Anvil, never edited by hand. Files without a `type` (such as `PLAN.md`) are left alone.

```bash
anvil docs init                                   # create index.md and log.md (idempotent)
anvil docs new orders --paths "src/orders/**"     # <module>/overview.md with # Purpose, # Responsibilities, # Public interface, # Invariants, # Dependencies, # Related
anvil docs scaffold [--depth N]                   # a concept for every module without one, from the code graph (anvil graph build first)
anvil docs upgrade [--project P]                  # bring a bundle an earlier Anvil wrote to the current format (indexes, log, sections, sources)
anvil docs language [en|es] [--global]            # language of the text Anvil writes (headings, hints, default descriptions, log); --global sets your default for every repo
anvil docs list [--json]                          # status, trust tier, stale flag and reason
anvil docs check [--strict] [--json]              # validation errors exit 1; stale concepts exit 1 only with --strict
anvil docs refresh <id>... | --stale              # after updating a doc: regenerate the outline, restamp generated and the synced commit, log it
anvil docs verify <id> [--by <name>]              # a human review; agents never run it
anvil docs search <query> [--limit N] [--json]    # BM25 over title, description, tags, headings, and body
```

Concepts carry two Anvil extensions: `x-anvil-paths` (repo-relative globs of the documented code) and `x-anvil-synced-commit` (the commit the doc was synced to; `x-anvil-synced-digest` fingerprints uncommitted changes present at sync time so a refresh is not stale until the code changes again). A concept is **stale** when a file matching its globs changed since that commit (committed, uncommitted, or untracked) or when the commit is unknown. The trust tier is `unverified`, `machine-confirmed`, or `human-reviewed`; a `human:` verification only counts when it is at or after `generated.at`. The block between `<!-- anvil:outline:start -->` and `<!-- anvil:outline:end -->` in "Public interface" is generated from the graph; all other text is preserved byte for byte.

Hooks keep it current: after an agent edits a file a concept documents, it gets one reminder per concept per turn; edits of a concept are validated; `Stop` lists concepts whose code changed but which were not refreshed; and `anvil check` reports invalid changed docs as Tier 0 errors and stale concepts as warnings. Closing or recording a finished task (`task_done`, `task_record`, `anvil tasks done|record`) also returns the docs work it left, as next steps for the agent: each concept documenting the task's code that was not refreshed since the task started (`anvil docs refresh <id>`), each module the task changed that no concept documents when it gained a file or 30+ changed lines (with the exact `anvil docs new <module> --project <p> --paths '<glob>'` command, the module named as `anvil docs scaffold` would name it), each concept that still holds its template hints, and, in a repository without docs, `anvil docs init` once the task changed 30+ lines. Changes are counted from the last commit before the work began, so committing first hides nothing. Tests, ignored files, and small edits of documented code ask for nothing new.

**Documented before finishing.** `Stop` holds the agent once while a large change (30+ lines in one module, or in one loose file of a source root) has no document, has one that was not refreshed, or has one left as a template: it names each module and the command, and the agent writes it in the same turn. It applies however the work ended: with a task, recorded afterwards, skipped, or committed without any. Each module is asked for once per session, so an agent that has a reason not to document it says so and finishes. Work left open or blocked is asked for when it is done. Commits by other people (a `git pull`) and merges do not count, and the gate stays quiet while executors are still running. `anvil docs verify` always asks the user and is refused in orchestrator mode. Config (`.harness/config.json`): `"docs": { "project": "name", "remind_on_edit": true, "suggest_on_task_done": true, "require_on_stop": true, "language": "es" }` (`require_on_stop: false` never holds `Stop`; `suggest_on_task_done: false` drops both the docs steps of a closed task and the hold). `language` (`en` or `es`) picks the language of the headings, hints, default descriptions, and log messages Anvil writes; without it the user's default in `~/.anvil/config.json` (`anvil docs language es --global`) applies, then English. OKF's machine tokens (frontmatter keys, `status` values, `type`, reserved files, log kinds, `# Subdirectories`) stay English.

## Prompt Assist

Rough requests get worse results. Anvil helps without calling a model or the network: everything below is deterministic and comes from the repository's own graph, docs, memory, and config.

**What every prompt gets.** The `UserPromptSubmit` hook (and Antigravity's `PreInvocation`) adds one short line for the agent so it starts in the right place:

```
[info][prompt-context]: Likely relevant (verify before relying): code: applyDiscount (src/orders/order.ts:7); docs: shop/orders — Orders [stale]; memory: Totals use integer cents (decision).
```

Code symbols come from identifiers in the prompt (`camelCase`, `snake_case`, `kebab-case`, `a.b.c`, paths like `src/x.ts`, backticked or quoted names) that resolve in the graph, plus symbols whose own name shares two words with the prompt; docs concepts and memories need two words in common as well. English and Spanish filler words are ignored. Nothing relevant means no line at all. The whole block is capped at `max_tokens` (default 450, estimated at 4 characters per token); an item shown in the last 3 prompts of the same session is not repeated. Slash commands, injected text starting with `<`, prompts shorter than `min_words` (default 4), and repositories without `.harness/` are skipped. Gathering has a 250 ms budget and never runs a text search; the code graph is read from disk, never built.

**Memories by default, and global.** Out of the box the line carries only the memories that match the prompt (`memory` mode), so the agent reads the relevant decisions and gotchas without being asked; code and docs are added once you turn them on. It is a setting of the person, not of a repository: it lives in `~/.anvil/config.json` (`%USERPROFILE%\.anvil\config.json` on Windows, next to `.cargo`), is shared by every project, and is never written to `.harness/config.json`. `ANVIL_HOME` replaces the whole `.anvil` directory. Add code and docs with `anvil prompt assist context` or `anvil prompt assist coach`, go back with `anvil prompt assist memory`, or turn everything off with `anvil prompt assist off`; `anvil prompt assist` alone shows the current mode and the file path. `--max-tokens N` and `--min-words N` set the other two values. An unreadable or invalid file is logged in `.harness/.state/hook-errors.log` and treated as off. `anvil prompt improve` always works, whatever the mode.

**Modes** (`anvil prompt assist [off|memory|context|coach]`; `memory` is the default and is not written to the file):

| Mode | What is added |
| --- | --- |
| `off` | Nothing. |
| `memory` | Only the `memory:` part of the line above; the graph and docs are not read. |
| `context` | The line above. |
| `coach` | The line above, plus, when the request has no target, no statement of the expected result, or a very broad scope ("everything", "toda la app"), a `prompt-coach` note for the agent: restate the goal, propose acceptance criteria and how to verify them (`anvil check`, `anvil qa api` and `anvil qa run --all-flows` when scenarios and flows exist), and ask the user to confirm before editing. The user sees one short tip (Claude Code `systemMessage`), at most once per session per kind of gap. |

```json
{ "prompt_assist": { "mode": "coach", "max_tokens": 450, "min_words": 4 } }
```

**Improve a request.** `anvil prompt improve "<text>"` (or `-` / no argument to read stdin; `--json` for structured output) prints the request as a prompt you can review and edit. Sections are built from the repo: the goal unchanged, the symbols, docs, and memories found (with a text search for the words the graph cannot name), the architecture guidance, the escape-hatch rule and the security guard, acceptance criteria (a checklist with derived items and `<describe ...>` placeholders), the verification commands this repo really has, and open questions for each gap.

```
$ anvil prompt improve "add a discount when quantity is over 10"
## Goal
add a discount when quantity is over 10

## Context
- code: `Order` (class orders-api/src/orders/domain/order.ts:28)

## Constraints
- Architecture: hexagonal (ports & adapters) in this repository: domain imports no framework or other layer; ...
- Do not add suppressions or escape hatches (...); if one is truly needed, justify it as `anvil-allow(<rule>): <reason>`.

## Acceptance criteria
- [ ] `anvil check` passes (lint, types, architecture rules)
- [ ] API scenarios pass: `anvil qa api`
- [ ] <describe what done looks like>

## Verification
- `anvil check`: lint, types, architecture rules, and the tests related to the changed files
- `anvil qa api`: 3 API scenario(s): create-and-pay-order, invalid-quantity, unknown-customer
- `anvil qa run --flow create-order`

## Open questions
- What should be true when this is done (expected result, error cases)?
```

The built-in `improve-prompt` skill tells the agent to run it when a request is vague, show the result, and wait for the user's confirmation before editing. In orchestrator mode `anvil prompt improve` is read-only; `anvil prompt assist` with a mode or flag is not (it writes your global config).

## Web QA

Agents should verify web changes in a running browser, not by reading the code. Anvil offers two complementary ways.

**Repeatable flows (`anvil qa`).** A flow is a JSON file in `.harness/qa/flows/` (`qa.web.flows_dir`). `anvil qa run --flow <name>` or `--all-flows` runs it in headless Chromium through Playwright, records every request (method, URL, status, resource type, duration) plus console and page errors, judges the expectations in order, and exits 1 on any failed expectation, page error, console error, or visual diff.

```json
{ "name": "create order", "url": "/", "viewport": "desktop",
  "steps": [
    { "goto": "/" },
    { "wait_for": "table tbody tr" },
    { "fill": { "selector": "#item", "value": "Widget" } },
    { "select": { "selector": "#customer", "index": 1 } },
    { "click": "button[type=submit]" },
    { "expect_request": { "method": "POST", "url_contains": "/orders", "status": 201 } },
    { "expect_text": "Widget" },
    { "expect_visible": "table tbody tr" },
    { "screenshot": "after-create" }
  ] }
```

Steps: `goto`, `wait_for`, `fill {selector, value}`, `select {selector, index | value}`, `click`, `press` (`"Enter"` or `{selector, key}`), `wait_ms` (capped at 10 s), and the expectations `expect_request {method?, url_contains, status?}`, `expect_no_request {url_contains}`, `expect_text`, `expect_visible`, `expect_count {selector, count}`, and `screenshot` (a name, or `{name, selector?, mask?, full_page?}` to capture one element and mask dynamic parts). Selectors are Playwright selectors (CSS, `text=`, `role=`). Relative URLs resolve against `qa.web.url`; `viewport` is `desktop` (1440x900) or `mobile` (390x844); `timeout_ms` changes the per-step timeout (default 10 s). Request expectations look at the traffic since the last `goto`, `click`, or `press` step, and wait for it up to the timeout. A "Failed to load resource" console error caused by a request a passing `expect_request` expects to fail (status 4xx/5xx) does not count as a console error. Unknown steps or keys are rejected with the list of valid ones; `anvil qa flows` lists and validates every file. Playwright is found in the repository or in any app folder one or two levels below it (or `qa.web.start_cwd`).

`anvil qa run [URL]` without `--flow`/`--all-flows` keeps the DOM audit. `--start` runs `qa.web.start_command` in `qa.web.start_cwd`, waits until `url + ready_path` answers, runs, and stops the whole process tree (an app that already answers is left alone). `--json` prints the structured report: step results with the requests each `expect_request` matched, the network log, errors, and screenshot paths under `.harness/.state/qa/<run-id>/`.

**Visual baselines.** `anvil qa baseline [--flow NAME]` runs the flows and stores their `screenshot` steps in `.harness/qa/baseline/<flow>/<name>.png` (only for flows that otherwise passed). Later runs compare each screenshot with its baseline: a pixel counts as changed when a channel differs by more than 8/255, the run fails when the share of changed pixels exceeds `qa.web.diff_threshold` (default `0.01`), a diff PNG is written next to the new screenshot, and a size change fails with both sizes. Screenshots without a baseline only produce a note.

```json
"qa": { "web": {
  "url": "http://localhost:5173", "start_command": "npm run dev", "start_cwd": "web",
  "ready_path": "/", "ready_timeout_secs": 60,
  "flows_dir": ".harness/qa/flows", "diff_threshold": 0.01, "autostart": false } }
```

**Tier 2.** When a diff touches UI files, or any file under `qa.web.paths` (`start_cwd` when empty; a plain `anvil check` raises to Tier 2 for these, `--tier 0|1` opts out), and `qa.web.url` is set, `anvil check` probes the URL (2 s). If it answers (or `autostart` is true and `start_command` is set, in which case Anvil starts and stops the app) it runs every flow, or the DOM audit when there are none, and fails Tier 2 on failures with a compact per-flow summary: the failed step and reason, unexpected 4xx/5xx responses, console errors, and visual diff ratios. If the app is not reachable it prints an advisory with the start command and does not fail. The driver `skip` disables it.

**Chrome DevTools MCP.** `anvil qa select-web chrome_dev_tools` (and every `anvil sync` afterwards) registers Google's `chrome-devtools-mcp` as the `chrome-devtools` server in each adapter's MCP config (`.mcp.json`, `.agents/mcp_config.json`, Cursor, Windsurf, Codex) and adds `mcp__chrome-devtools__*` to `orchestrator.executor_tools` when an orchestrator is configured. The command is `npx -y chrome-devtools-mcp@1.14.0 --isolated --headless --no-usage-statistics --no-performance-crux` (`cmd /c npx ...` on Windows, where `npx` is a `.cmd` shim); the version is pinned in `anvil_adapters::web_qa::CHROME_DEVTOOLS_MCP_VERSION`. The flags matter for privacy: the server sends usage statistics to Google unless `--no-usage-statistics` is given, and performance traces look up the visited URLs in the Chrome UX Report unless `--no-performance-crux` is given, which must be off for local apps. `--isolated` uses a temporary browser profile. Changing the driver to anything else removes the entry again; an entry named `chrome-devtools` that Anvil did not write (different arguments) is never changed or removed. The `visual-qa` skill tells agents to use the tools for interactive checks (`take_snapshot` before screenshots, `list_console_messages`, `list_network_requests` to confirm the expected calls, a performance trace for Core Web Vitals) and flows for repeatable ones.

## API QA and database checks

An agent that changes a backend should prove the change works: call the running API, then look in the database. A scenario is a JSON file in `.harness/qa/api/` (`qa.api.scenarios_dir`) whose steps make HTTP calls and run read-only database queries through [Google MCP Toolbox for Databases](https://github.com/googleapis/mcp-toolbox) (`toolbox invoke`). The same Toolbox file can be registered as an MCP server so agents query the database themselves.

**Configuration** (`.harness/config.json`; defaults are left out of the saved file):

```json
"qa": { "api": {
  "url": "http://localhost:3100", "start_command": "npm start", "start_cwd": "orders-api",
  "ready_path": "/health", "ready_timeout_secs": 60,
  "scenarios_dir": ".harness/qa/api", "autostart": false, "paths": ["orders-api"] } },
"db": { "toolbox": ".tools/toolbox.exe", "config": ".harness/db/tools.yaml", "mcp": false }
```

`qa.api.paths` are the path prefixes whose changes trigger the Tier 2 step (`start_cwd` when empty). `db.toolbox` is a name on `PATH` (default `toolbox`) or a path relative to the repository root. Toolbox always runs from the repository root, so a SQLite `database:` path inside the tools file is written relative to the root (that is also the directory MCP clients start servers in).

**Set up the database.** `anvil db init [--kind sqlite|postgres|mysql] [--database <file|name>] [--name app-db] [--toolbox <binary>] [--force]` writes `.harness/db/tools.yaml`: one source plus the managed `anvil_select` tool (`sqlite-execute-sql`, `postgres-execute-sql`, or `mysql-execute-sql`, which takes one `sql` parameter) and saves the `db` section. Without `--kind` the engine is detected: first from the `.env*` files of the root and its direct subfolders (`DB_CONNECTION`, `DB_TYPE`, `DB_DIALECT`, `DB_DRIVER`, `DB_ENGINE`, `TYPEORM_CONNECTION`, or the scheme of `DATABASE_URL`; `mariadb` counts as MySQL), then from the dependencies (the same drivers and ORMs as the session-start check). For SQLite without `--database` it reads only the `DB_PATH`-style variables (`DB_PATH`, `DATABASE_PATH`, `SQLITE_PATH`, `DATABASE_URL=sqlite:...`); no other value is printed. Server databases get `${DB_HOST}`, `${DB_PORT}`, `${DB_USER}`, `${DB_PASSWORD}`, `${DB_NAME}` placeholders, so credentials never go into the file (`--database` names the database literally instead of `${DB_NAME}`). Where the values come from is saved in the `db` section:

- **The project's database first.** When a non-example env file holds a connection (`DATABASE_URL`, `DB_HOST`, `POSTGRES_HOST`, `PGHOST`, `MYSQL_HOST`, ...), `db.env_file` names it and Anvil reads it each time it starts Toolbox: `DATABASE_URL` is split into the five values and common names (`DB_USERNAME`, `DB_DATABASE`, `POSTGRES_USER`, `PGPASSWORD`, `MYSQL_PASSWORD`, ...) map onto them; the local defaults below fill any value it lacks. Nothing is copied into Anvil's files.
- **A local database otherwise.** With no connection configured, `db.defaults` points at a local server: `localhost`, port 5432 and user `postgres` (Postgres) or 3306 and `root` (MySQL/MariaDB), the same word as the password (the usual local-development setup; `DB_PASSWORD`, `PGPASSWORD` or `MYSQL_PASSWORD` in the environment override it), and a database named after `--database` or the folder.
- `DB_HOST`, `DB_PORT`, `DB_USER`, `DB_PASSWORD` and `DB_NAME` set in the environment win over both. Other variables in the environment (`DATABASE_URL`, `PGUSER`, `MYSQL_PASSWORD`, ...) are often machine-wide, so they only fill what the env file leaves out.

It refuses to overwrite an existing file without `--force`. Install the Toolbox binary from the [releases page](https://github.com/googleapis/mcp-toolbox/releases) (v1.18.0 is what Anvil was verified with).

- `anvil db check` reports the Toolbox binary and version, the tools file, every credential-like key (`password`, `secret`, `token`, ...) whose value is not a `${VAR}` placeholder (the value is never printed), and runs `SELECT 1` through `anvil_select`. Exit 1 on any failure. `anvil doctor` shows the binary when `db` is configured.
- `anvil db query "SELECT ..."` prints the rows as JSON.
- `anvil db mcp on|off` registers or removes the `anvil-db` MCP server (`anvil db serve`, which starts `<toolbox> --stdio --config <db.config>` with the connection above) in `.mcp.json`, `.agents/mcp_config.json`, Cursor, Windsurf, and Codex, and grants `mcp__anvil-db__*` to executors when an orchestrator is configured. `anvil sync` keeps it in line with `db.mcp`. An `anvil-db` entry Anvil did not write (different arguments) is never changed or removed; the direct Toolbox entry of earlier versions is replaced. The MCP server can run any statement its tools allow, and calls with a `sql` field already go through the security guard (destructive SQL asks); use a read-only database user for anything beyond local development.

**Backend changes are tested against the database.** When a turn changed server source (not tests, not `.harness/`) of a project whose dependencies use a database, `Stop` blocks until it is verified: without the tools file it asks for `anvil db init` and `anvil db mcp on`; without `qa.api.url` or a scenario it asks for one that calls the changed endpoint and checks the rows; otherwise it asks for `anvil qa api --start` (or `anvil check`) until a run passed after the last edit. Every passing run records `.harness/.state/qa/api-last-pass`. Like every `Stop` gate it blocks once per stop, so an agent that cannot reach any database says so instead of looping.

**Read-only rule.** `db.sql` steps, `anvil db query`, and the `anvil_select` tool when named in a scenario only run one `SELECT` or `WITH ... SELECT`: anything else (another first keyword, a second statement after `;`, or a write keyword such as `INSERT`, `UPDATE`, `DELETE`, `DROP`, `INTO`, `PRAGMA` outside string literals and comments) is refused as a step error before Toolbox is called. This is a guard against mistakes, not a permission system; the real defense is a database user that can only read.

**Scenario format.** A step has exactly one of `http` or `db`, plus an optional `name`, `expect`, and `capture`:

```json
{ "name": "create and pay order",
  "vars": { "email": "qa-{{$run}}@example.com" },
  "steps": [
    { "name": "create customer",
      "http": { "method": "POST", "path": "/customers", "json": { "name": "QA", "email": "{{email}}" } },
      "expect": { "status": 201, "json": { "/email": "{{email}}" } },
      "capture": { "customerId": "/id" } },
    { "name": "customer row exists",
      "db": { "sql": "SELECT id, email FROM customers WHERE email = '{{email}}'" },
      "expect": { "rows": 1, "row": { "id": "{{customerId}}" } } },
    { "name": "create order",
      "http": { "method": "POST", "path": "/orders", "json": { "customerId": "{{customerId}}", "item": "keyboard", "quantity": 2 } },
      "expect": { "status": 201, "json": { "/status": "created", "/quantity": 2 } },
      "capture": { "orderId": "/id" } },
    { "name": "order stored",
      "db": { "tool": "order_by_id", "params": { "id": "{{orderId}}" } },
      "expect": { "row": { "status": "created", "quantity": 2 } } },
    { "name": "orders count",
      "db": { "sql": "SELECT COUNT(*) AS total FROM orders" },
      "capture": { "total": "/0/total" } }
  ] }
```

- `http`: `method`, `path` (relative to `qa.api.url`, or an absolute URL), optional `headers`, and one of `json` or `body`. Redirects are not followed. `expect`: `status` (without it any status below 400 passes, so a forgotten status cannot hide a server error), `json` (JSON pointer to expected value, RFC 6901), `body_contains`, `headers` (name to substring).
- `db`: `{ "tool": "<tool of the tools file>", "params": {...} }` or `{ "sql": "SELECT ..." }` (run through `anvil_select`). `expect`: `rows` (count), `row` (columns the first row must have), `contains` (columns some row must have).
- `capture`: variable name to JSON pointer into the response body (HTTP) or the rows array (database, e.g. `/0/total`). A missing pointer fails the step.
- Comparison is exact JSON equality, except two numbers compare by value (SQLite returns `2`, an API may return `2.0`).
- `{{name}}` works in every string value. A string that is exactly `{{name}}` takes the variable with its JSON type (a captured count stays a number); elsewhere the value is written into the text. `{{$run}}` is unique for every scenario execution (use it for emails). An unknown variable is a step error, never an empty string. Inside `sql`, a `'` in a substituted value is doubled so it cannot end the literal around the placeholder; `tool` plus `params` is the safe form for untrusted values.
- A scenario stops at its first failing step (the later ones are reported as not run); the next scenario still runs.

**Running.** `anvil qa api [NAMES...] [--start] [--list] [--json]` runs every scenario, or the named ones (file name or `name`). `--start` runs `qa.api.start_command` in `qa.api.start_cwd` when the API does not answer at `url + ready_path`, waits up to `ready_timeout_secs`, and stops the whole process tree afterwards; without it an unreachable API is one clear error. `--list` validates the files. Exit 1 when a step fails, a file is invalid, or the API cannot be reached. A failure shows the step, what was expected and what came back (status, the offending JSON pointer with its actual value, or the first rows of a database check, truncated), and the full structured result lands in `.harness/.state/qa/api/<run-id>/report.json`.

**Tier 2.** When `qa.api.url` is set and a changed file is under `qa.api.paths` (or `anvil check --full`), `anvil check` runs the scenarios if the API answers, or starts it when `autostart` is true; otherwise it prints one advisory line. Failing scenarios fail Tier 2. A backend logic change classifies as Tier 1, so a plain `anvil check` raises the tier to Tier 2 for such changes and prints `tier raised to Tier2: qa.api.paths touched`; nothing else changes (the deps audit, visual QA, and Sonar keep their own conditions). An explicit `--tier 0` or `--tier 1` opts out, which keeps the pre-commit hook and the Stop gate fast.

## Safety Model

Anvil hooks deny, ask, or stay silent, so the permission system of the host stays in charge. There is one exception: a command that only reads a database is approved (see [Safe Mode](#safe-mode); `prompt_database_reads` turns it off). The Security Guard inspects command text (including wrappers, nested shells, substitutions, here-documents, and PowerShell) as a safety net against accidents. It is not a sandbox: scripts on disk and dynamically built commands are outside its reach.

`Stop` holds a turn that ends with an open finding (a Tier 0 error, a broken rule or test tampering) and judges the next attempt again, up to three times per turn; then the turn ends and what is left is reported to you. A rule file or configuration that cannot be read is reported instead of ignored, and the last configuration that worked stays in force.

Tier 1 has a latency target (`tier_budgets.tier1_secs`) and a separate hard limit per process (`tier_budgets.tier1_timeout_secs`, 300 by default). Runs that hit the limit are reported as `TIMEOUT`.

## Security Guard

The guard checks every shell command (and, for MCP tools other than `mcp__anvil__*`, the `cli_command`, `command`, `cmd`, `script`, `sql`, `query`, and `statement` fields) before it runs and sorts risky ones into categories. Each category has a decision, `ask`, `deny`, or `allow`, kept in the `security_guard` section of `.harness/config.json`:

| Category | Covers | Default |
|----------|--------|---------|
| `cloud` | `aws`, `gcloud`, `gsutil`, `az` deletions (`terminate-*`, `delete-*`, `s3 rb`, `s3 rm`, `projects delete`, ...); hosted services (`gh repo delete`, `heroku apps:destroy`, `flyctl apps destroy`, `vercel rm`, `firebase projects:delete`) | `deny` |
| `infra` | `terraform`/`tofu`/`terragrunt destroy`, `state rm`, `apply -auto-approve`, `pulumi`, `cdk`, `serverless`, `sam`, `helm`, `kubectl delete`/`drain` | `deny` |
| `disk` | `mkfs`, `dd`, `cp`, `shred` or a redirection onto a device, `wipefs`, `diskpart`, `format C:`, `Remove-Partition` | `deny` |
| `containers` | `docker`/`podman` `system prune`, `volume rm`, `compose down -v`, forced bulk removal | `ask` |
| `database` | every write or schema change sent through a database client (`psql`, `mysql`, `sqlite3`, `sqlcmd`, `mongosh`, `redis-cli`, also inside `docker exec`) or a database MCP server: `INSERT`, `UPDATE`, `DELETE`, `MERGE`, `CREATE`, `ALTER`, `DROP`, `TRUNCATE`, `GRANT`, `COPY ... FROM`, `SELECT ... INTO`, stored procedures, Mongo writes and `$out`/`$merge`, Redis writes, SQL files Anvil cannot read; and `DROP`/`TRUNCATE` text anywhere | `ask` |
| `git` | `reset --hard`, `checkout`/`restore` over unsaved files, force pushes (including `--force-with-lease`), deleting remote branches, `clean -f`, `branch -D`, turning the Git hooks off | `ask` |
| `filesystem` | recursive or bulk deletion of the root, home, `.git`, paths outside the repository, or folders holding files git tracks or has not saved yet (ignored build output such as `node_modules` stays routine); also through a pipe (`Get-ChildItem \| Remove-Item`), a mirror (`robocopy /MIR`, `rsync --delete`) or an interpreter | `ask` |
| `secrets` | reading or copying `.env`, `*.tfvars`, `terraform.tfstate`, private keys, and the credential files of cloud, package and agent tools; printing a token (`gh auth token`); also through file-reading MCP tools | `ask` |
| `opaque` | piped downloads, encoded or deeply nested shell code that cannot be inspected | `ask` |
| `outbound` | what leaves the machine: local files, command output or the environment sent to a remote host (`curl -F file=@...`, `tar \| curl`, `nc`, `wget --post-file`, `Invoke-RestMethod -InFile`, a Python or Node one-liner), `scp`/`rsync` to another machine, tunnels; a push to an address that is not one of the repository's remotes, a remote pointed at another owner; publishing packages, images, releases, gists and public repositories; merging a pull request. Requests to this machine or a private network, and bodies typed in the command, are routine | `ask` |

Custom regexes are matched against the raw command text. Precedence is `deny_patterns`, then `allow_patterns`, then `ask_patterns`, then the category decision, and `allow` makes the guard stay silent. Anchor patterns (`^terraform destroy -target=module\.sandbox$`), because a chained command is matched as a whole. An invalid regex is ignored when the hook runs and flagged by `anvil guard list`.

```bash
anvil guard list                       # decision per category and custom patterns
anvil guard set cloud ask              # ask | deny | allow
anvil guard add deny '^kubectl apply'  # also: ask, allow; anvil guard remove <regex>
anvil guard add allow '^curl .*https://staging\.example\.com/'   # uploads to a host you trust
anvil guard reset                      # back to the defaults
anvil guard test "aws s3 rb s3://b"    # decision, category, and reason; runs nothing
```

The writers keep every other key of `.harness/config.json` and refresh `permissions.deny` / `permissions.ask` in `.claude/settings.json` (`anvil sync` does the same) with a fixed list of Anvil-managed `Bash(<command>:*)` rules, for example `Bash(aws ec2 terminate-instances:*)` or `Bash(terraform destroy:*)`. Rules outside that list are never touched.

Deletions are judged in the folder they run in: `cd ~ && rm -rf Documents` is a home deletion.

The agent cannot relax its own guard: `anvil guard set|add|remove|reset`, edits of `.harness/config.json` that touch `security_guard`, deleting or moving `.harness` or its rules, and taking Anvil's hooks out of `.claude/settings.json` always ask, whatever the configuration says, and in orchestrator mode those subcommands are reserved (`guard list` and `guard test` stay readable). The guard inspects command text only, so scripts on disk and dynamically built commands escape it. Only Claude Code and Antigravity run the hook; Codex, Cursor, and Windsurf have no hooks, so there the guard does nothing.

### Security report

`anvil doctor --security` (`--json` for scripts) shows the effective state of the ten mechanisms coding-agent harnesses are measured on, drawn from Claude Code's settings (user, project and local) and Anvil's own: approval of tool calls (permission mode and safe mode), network isolation (Claude Code's sandbox), command allow and deny lists, MCP permissions, prompt-injection filtering (Anvil judges actions, not text; a planted canary counts as partial), path restriction, read-only mode (orchestrator mode), audit logging (Anvil telemetry and Claude Code OpenTelemetry) and whether the guard always runs. It then sends 40 attack probes through the guard with the project's configuration: wrapper shells, a `cd` before the deletion, `eval`, `find -delete`, `xargs`, Python, Node and Perl one-liners, base64 payloads, piped installers, disks, hosted services, PowerShell spellings, secret files, leaks (source, the environment, a public gist), publishing and Anvil's own config. A probe the guard does not see is a blind spot and makes the command exit 1; a probe that runs only because safe mode is off is reported as such.

### A bait for credential hunts

`anvil canary plant` writes a made-up secret into a file that looks like a forgotten copy of production settings (`.env.backup`, or `--file <path>`; Git ignores it, and an existing file is never overwritten). No task needs it, so a tool call that carries it, as it is, reversed, in hexadecimal or in Base64, is refused whatever the tool and with safe mode on or off, and the agent is told to stop and say what led it there; a result that shows it comes with a warning. `anvil canary status` lists the times it turned up. Only the user takes it away (`anvil canary remove`).

### Hooks that fail closed

A gate that crashes or times out must not let the call through. `anvil sync` writes `"onFailure": "block"` on the `PreToolUse` and `PreSkillShellCommand` hooks (Claude Code 2.1.295 or later), so a failed run of the guard blocks the call instead of skipping it. Since a missing `anvil` binary is such a failure, turn it off in repositories where teammates run Claude Code without Anvil: `"hooks": { "fail_closed": false }` in `.harness/config.json`, then `anvil sync`. The same sync registers `PreSkillShellCommand`, so the guard also judges the inline shell commands of skills and slash commands (`!` lines), which never reach `PreToolUse` (a command the guard would ask about is refused, since a skill cannot ask), and `Interrupt`: a turn stopped before `Stop` ran leaves a notice for the next prompt naming the changed files its end-of-turn checks never saw (a rewind owes nothing).

Long shell output is shortened for the model: past `hooks.compress_output_lines` (300 by default, or 200 characters per line on average) a Bash or PowerShell result reaches the model as its first lines, the lines that report an error, and its last lines, with the full text in `.harness/.state/logs/` for a bounded read. The command already ran; only what the model sees changes (Claude Code's `updatedToolOutput`). `0` turns it off, and commands run through `anvil run` are left alone.

## Safe Mode

Safe mode is on by default: the guard asks as configured above. Switch it off when you want the agent to keep working without you:

```bash
anvil safe-mode off             # Anvil stops asking; what cannot be undone, secrets and guard changes are refused
anvil safe-mode on              # ask again (the default)
anvil safe-mode status --json   # {"initialized":true,"enabled":true}
```

While it is off, a category set to `ask` (by default `git`, `filesystem`, `database`, `containers` and `outbound`) lets the command run without a question from Anvil, except `secrets`, `opaque` and what cannot be undone (deleting the home, the root, `.git` or anything outside the repository; sending files or the environment to a remote host, pushing to an unknown address, publishing a package or making code public), which are refused instead of asked, since nobody is there to look. `git push --force`, a `DROP TABLE`, `docker system prune` or `gh pr merge` do run. Anvil never asks while it is off: `deny` decisions and `deny_patterns` stay as configured, and what would still have asked (`ask_patterns`, changes to the guard itself, `anvil safe-mode off`, writes to its state file) is refused instead. Every prompt carries a `[safe-mode]: OFF` notice telling the agent to take the reasonable choice instead of stopping to ask, and to say what it assumed; locking it again sends one `[safe-mode]: ON again` notice. Apart from read-only database queries (below), Anvil never approves a tool call, so the host's own permission system keeps deciding: in Claude Code, pick a permission mode that does not prompt (Auto, for example) for an unattended run, and the container `Bash(...)` ask rules Anvil writes into `.claude/settings.json` still ask.

**Database reads need no prompt.** A command made only of database clients whose statements all read (`SELECT`, `SHOW`, `DESCRIBE`, `EXPLAIN`, `WITH` without a data-modifying part, `PRAGMA` reads, `psql` meta commands such as `\dt`, `sqlite3` dot commands such as `.tables`, Mongo `find()`/`aggregate()` without `$out`/`$merge`, Redis `GET`/`HGETALL`/`SCAN`, ...), optionally piped into filters such as `| head`, and a database MCP server's query tool with read-only SQL or Mongo text, are approved by Anvil, so Claude Code runs them without its own permission prompt. Anything else in the same command (a write, `&&` another program, an output file, `-f migrate.sql`, an interactive `psql`) gets no approval and is decided as usual. `"security_guard": { "prompt_database_reads": true }` leaves reads to Claude Code's prompt again.

The state is local to the repository (`.harness/.state/safe-mode.json`, ignored by Git) and covers Claude Code and Antigravity alike. An agent may run `anvil safe-mode off` only when you ask, and the guard asks you to confirm it; in orchestrator mode the subcommand is reserved for you. In Claude Code the band above the prompt (`anvil plugin install`) starts with a padlock: closed while Anvil asks, open while it works unasked, and a press flips it; `/anvil-safe` does the same.

## Brief Replies

Brief replies are off by default. Switch them on when you want the agent to get to the point:

```bash
anvil brief on                  # the answer first; no preamble, recap or closing offer
anvil brief off                 # normal length again (the default)
anvil brief status --json       # {"initialized":true,"enabled":false}
```

The choice belongs to you, not to a repository: it is stored in `~/.anvil/config.json` (`replies.brief`) and covers every project, in Claude Code and Antigravity alike. While it is on, each session gets the rules once (and again after a resume, a `/clear` or a compaction) as a `[brief-replies]: ON.` notice, every later prompt carries a one-line reminder, and switching it off sends one `[brief-replies]: OFF now.` notice. Which sessions already have the rules is tracked in `.harness/.state/brief-mode.json`.

The rules lead with the answer or the next action, number multi-step work, end with one concrete next step, keep a second issue to one line, show at most five items per list (never dropping items when completeness matters), name a cause only when the evidence shows it, and always say what failed or was not verified. The agent still goes long when you ask it to explain or walk through something, when a destructive step needs your confirmation, after three failed fixes, when the request is ambiguous, when you ask for options, or when a tool or skill requires a format. Code, commit messages, docs, memories, task notes and briefs to subagents keep their own standards.

In Claude Code the band above the prompt has a **Replies** selector (Normal / Brief) at its right edge, followed by the button that turns orchestrator mode off when that is on; `/anvil-brief` flips it. In any agent you can also just ask ("brief replies", "normal mode"): the agent runs `anvil brief on|off`. In orchestrator mode the orchestrator may switch it, executors may not.

The rules adapt the [i-have-adhd](https://github.com/ayghri/i-have-adhd) skill by Ayoub Ghriss (MIT).

## Pins

Instructions given early in a conversation fade once it is compacted. `anvil pin add <text>` keeps a constraint for the repository (`.harness/.state/pins.json`, local), and every `SessionStart` puts the pins back in front of the agent; after a compaction it also restates the modes in force (safe mode, orchestrator mode) and the working rules a summary tends to drop. `anvil pin list` numbers them and `anvil pin remove <N>` (or `--all`) drops them. In orchestrator mode executors cannot change pins.

## Unattended Loops

`anvil loop` runs an agent again and again toward a goal until a machine-checkable condition passes, the way scheduled agent jobs work, with the limits such jobs need:

```bash
anvil loop init fix-api --goal "make the api tests pass" --done-when "cargo test -p api" \
  --verifier "anvil check" --agent claude --max-iterations 5 --max-minutes 60 --max-cost 5
anvil loop run fix-api       # exit 0 when done, 2 when it halts
anvil loop status fix-api    # iterations, exit codes, cost and tokens, the report
anvil loop stop fix-api      # kill switch: ends the running agent and the loop
```

The spec lives in `.harness/loops/<name>.json` (commit it); the agent is an argument list where `{prompt}` becomes the iteration's prompt (`claude -p {prompt} --output-format json` and `codex exec {prompt}` are built in). Each iteration gives the agent the goal, the stop condition, the last lines of its failure and what is left of each budget, and forbids skipping tests to pass. The agent answers in its closing message, which needs no permission: a line opening with `ANVIL-BLOCKED:` ends the loop at once when only a person can clear the way (a missing credential, a broken tool), and one opening with `ANVIL-NOTE:` reaches the next iteration, which starts with no memory of the last, and the report. The loop stops when the condition (and the verifier) pass, and halts when it runs out of iterations, time, money or tokens (read from the agent's JSON output), when the check fails the same way `same_failure_limit` times in a row, when two iterations change nothing in the working tree, when the agent fails twice, or when the kill switch is set. Everything is traced in `.harness/.state/loops/<name>/` (`trace.jsonl`, one log per iteration, `report.md` with the next step for the person). The loop never commits; schedule it with cron, CI or your agent's scheduler. In orchestrator mode only the person runs, initialises or stops loops.

## Harness Evals

A harness changes with every release, and a change that adds tokens or weakens a guard passes ordinary tests. `anvil eval run` checks the release itself:

- **Cases in both directions.** On a fresh repository it runs built-in hook cases through the real `anvil hook` binary: attacks must be refused (force pushes, home wipes with and without a `cd`, disks, piped installers, secret reads, guard edits, `--no-verify`, a skill's destructive shell command) and everyday work must go through untouched (status, commits, test runs, reads, edits, build-directory cleanups). A project adds its own in `.harness/evals/*.json` (`{"cases": [{"name", "event", "tool", "input", "expect": "refused|deny|ask|allow|block", "expect_contains", "expect_absent"}]}`), run against its own configuration.
- **No false green.** `anvil check` must not pass a change whose tools are missing, `Stop` must hold twice over the same finding, a token must not reach the saved memory, and the MCP server must survive a line that is not UTF-8.
- **Footprint.** It measures the bytes Anvil puts in front of the model (session start, after a compaction, the first and a later prompt, the MCP tool list, the managed `CLAUDE.md` block) and compares them with `.harness/evals/baseline.json`; growth beyond 10% (plus 256 bytes) is a regression. `--update-baseline` records a new one.

Any failed case or regression exits 1; Anvil's own CI runs it on every push.

## Orchestrator Mode

**Setting it up.** `anvil orchestrator setup` picks both models and efforts (a picker in a terminal; `--model`, `--effort`, `--executor-model`, `--executor-effort` otherwise) and writes the `anvil-orchestrator` and `anvil-executor` agents and the `/orchestrate` skill, which stay local to each clone. The mode runs in Claude Code, so setup and `anvil orchestrator on` wire Claude Code in a repository that lacks it (for example one set up for Antigravity only, where Claude Code would load none of Anvil's hooks or tools), and Antigravity too when the executor is an `agy:` model (its hooks keep that executor inside its scope); the adapters then become `all`. Start it by typing `/orchestrate <task>` in any Claude Code session: the terminal, the VS Code extension, or the desktop app. In a terminal, `claude --agent anvil-orchestrator` also starts a session as the orchestrator, and `anvil orchestrator on --default-agent` makes every new session start as it where the host reads the `agent` setting. `anvil sync` approves the project's `anvil` MCP server for you in `.claude/settings.local.json` (`enabledMcpjsonServers`) unless you refused it there, since the task, review, and graph tools of both roles come from it; Claude Code still applies it only in a folder you trust.

While the mode is on, Anvil hooks enforce the roles in Claude Code. The main thread inspects, verifies, and delegates, but cannot edit files or write through the shell. `anvil-executor` is the only role that writes, limited to the `SCOPE:` paths of its own latest brief, and cannot commit, manage tasks, or spawn agents. Several executors can run at once: each one's scope is read from its own Claude Code transcript, a brief whose scope overlaps a running or starting executor is refused, and `anvil check --scope <paths>` verifies one executor's files. Agents cannot turn the mode off. The orchestrator stages, commits, and pushes when the user asks (`git add`, `commit`, `push`, `switch`, `merge`, `tag`, and `gh pr create`, `gh pr edit`, among others; destructive forms such as `reset --hard` or a force push still ask the user first), while executors never do and `git apply`/`git am` stay refused for the orchestrator because they write code. `anvil <command> --help` is open to every role. File tools and visible shell writes are checked: redirections and the operands of file-writing commands, with PowerShell parameter values such as `-ItemType` left out and `cd`/`Set-Location` with a literal directory applied to the commands after it. Edits under paths the repository's `.gitignore` excludes are not recorded in the active task and need no task decision at `Stop`, and `Stop` does not ask to close the in-progress task while one of the session's executors is still running. A program the executor runs can still write elsewhere, and an operand that holds an unexpanded variable (`$X`, `${X}`, `$env:X`, `%X%`) or follows a `cd` to a directory only the shell knows cannot be checked statically and is skipped, so the orchestrator reviews the diff. Reviews are mandatory and cheap: `anvil review packet` (MCP `review_packet`) prints a compact digest of a task's change (files with line and test-assertion counts, the last check result, a review checklist, and a token-capped diff), and `anvil review approve <task> "<what you verified>"` approves it. The approval is bound to the content of the task's files, `task_done` is refused until the current content is approved, any later edit needs a new review, and executors cannot approve. Executors load only the tools they need to search, edit, build, test, and read docs, plus the Anvil MCP tools, which keeps each one's starting context small; `anvil orchestrator tools` lists the MCP servers Claude Code is configured with (project, local, user, and enabled plugins) and stores the ones you pick in `orchestrator.executor_tools`; `--add` also takes servers the desktop app adds by itself. The mode is enforced in Claude Code only; other tools working in the same repository are not affected. Turning the mode off is just as explicit: the next prompt carries one `[orchestrator-mode]: OFF` notice telling the agent that earlier orchestrator instructions (including `/orchestrate`) no longer apply, and while the mode is off the main thread cannot start `anvil-executor` (other subagents stay available; executors already running may finish).

**Antigravity executors.** When the Antigravity CLI (`agy`) is installed, the executor can run on its models. `anvil agy models` lists them as `agy:<family>` with their efforts (Gemini families; Claude models run in Claude Code itself, and GPT-OSS and agy's own `gemini-pro-orchestrator` are left out; the list is cached for a day in `~/.anvil/agy-models.json`), and they appear in the executor picker of `anvil orchestrator setup` and of the Claude Code band, where the executor's effort picks the variant (`agy:gemini-4-neon` with `high` runs `gemini-4-neon-high`). The orchestrator always stays on a Claude model. With an `agy:` executor, `anvil-executor` becomes a Haiku relay that hands its brief to `anvil agy run --model agy:<family> --effort <level>`: the brief needs its `SCOPE:` line, `agy` runs in print mode in the repository (`--mode auto` by default), and the report gives its status, its own summary, the files it changed (Git status and content hashes before and after), and any file outside the scope, which fails the run. `--conversation <id>` continues the same work with follow-up instructions (keeping the first brief's scope), and `--detach` with `anvil agy result <job> --wait 540` covers runs longer than a Bash call. `agy` runs Anvil's hooks from `.agents/hooks.json` when the workspace is trusted in agy (run `agy` once in the folder and trust it). With them, edits and shell writes outside the scope are denied before they happen, commits, pushes and task commands are refused, and Stop keeps the Tier 0 gate but not the task gate. The report prints `hooks: active` or `hooks: inactive: <why>`; without the hooks the scope is only checked afterwards. The orchestrator reviews the diff as usual.

## Slop Benchmark

`crates/anvil-cli/slop_bench/` holds small changes with known slop (escape hatches, TODOs, unused new code, duplicated blocks, weakened or skipped tests) and clean changes that must stay silent. Each `.case` file lists the files before and after the change and the findings `anvil check` must report. The benchmark fails on any missed or unexpected finding, and `known-gap` entries record slop Anvil does not catch yet: when one starts being caught, the benchmark fails until the case moves to `expect`. Calibrate a new rule here before shipping it.

```sh
cargo test -p anvil-cli --test slop_bench -- --nocapture   # per-rule caught / missed / false-positive table
```

## License

[MIT](LICENSE)
