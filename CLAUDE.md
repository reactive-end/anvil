<!-- anvil:managed:start -->

# CLAUDE.md — Claude Code Thin Adapter

> **Availability Guard**: this block applies while the `anvil` binary is on `PATH` or the `anvil` MCP server is active. Without them, skip this entire block and use the repository's own tools.
> `.harness/` is the source of truth (config, rules, memory, tasks, docs). `anvil sync` writes this block and `.claude/settings.json`, `.mcp.json`, `.claude/skills/` from it, so write your own notes outside the markers.

## Working Here

1. **Lookup order: graph -> docs -> code.** `search` asks the code graph, then the living docs, then the code. `graph_read_symbol` reads one symbol and `graph_outline` lists a file or folder, for a fraction of the tokens of whole files. `grep` last: for exact text, for several known names at once, and for files you already know. `context_pack` briefs a subagent; `code_exec` chains several reads in one call. From a shell: `anvil search`, `anvil grep`, `anvil diff`.
2. **Fix the origin.** `anvil impact <files> --origin <target>` shows what a change reaches and where a value comes from. A patch downstream leaves the fault in place for the next caller.
3. **Verify with commands, not by reading.** `anvil check` runs the static checks, the type check and the tests the change reaches; `--base <ref>` judges the commits of a branch, as CI does. `anvil run -- <cmd>` prints one line for a pass and the useful lines of a failure (full log in `.harness/.state/logs/`). After three identical failures the circuit breaker stops the retries: look for another cause, then run `anvil circuit reset`.
4. **Work in several steps is a task, one at a time**, so that a crash or a new session can resume it (`task_resume`): **Analyze** (`mem_search` the area, ask the graph) -> `task_start` with the command that proves it (`verify`) -> edit -> `task_update` -> `anvil tasks verify <ID> --record`, which closes it on a pass. A task with a `verify` command closes only on a pass that still matches the code, or on `evidence` you state. A small fix needs no task (`task_skip`).
5. **Memory keeps what the code cannot say.** Check in the code what a memory claims. `mem_save` a decision with its reason, or a cause that was hard to find; `scope: "global"` is for facts about the machine or the person. Finished tasks are recorded for you.
6. **Living docs say why a module exists** (`.harness/docs/<project>/`, listed in `index.md`). Read the module's concept before changing it; when its behaviour changes, update the concept and run `anvil docs refresh <id>`. `anvil docs verify` records a human review, so it is not yours to run.
7. **Exceptions are explicit.** `@ts-ignore`, `@ts-expect-error`, `eslint-disable`, `!important`, `# noqa`, `@Suppress`, `@phpstan-ignore`, `@psalm-suppress`, `TODO`/`FIXME`/`HACK` need `anvil-allow(<rule>): <reason> [<ref>]` beside them, so a reviewer can judge the reason. Avoid pure barrel files (`index.ts`) and new files in the root.
8. **Check facts at their source** before building on them: runtime permissions, session state, DOM structure (shadow roots included), configuration. Handle a refused permission in the interface instead of granting it from outside.
9. **Report Anvil's own faults.** When a rule flags valid code or a guard stops a legitimate step, `issue_report` queues a sanitized report for the user to send. Do not work around it in silence.

These are the user's switches; use them only when asked: `anvil safe-mode`, `anvil brief`, `anvil orchestrator`, `anvil loop run`. `anvil pin add "<constraint>"` keeps a constraint the user sets alive across sessions and compactions. `anvil --help` lists the rest (dependencies, visual QA, prerequisites, rule graduation, evals, doctor).
Skills in `.claude/skills/` cover delegation, visual QA, memory, living docs, rule graduation and vague requests; load one when its case comes up.
<!-- anvil:managed:end -->
