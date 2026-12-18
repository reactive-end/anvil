---
okf_version: "0.3"
---

# Subdirectories

* [isolation](isolation/index.md) - PreToolUse isolation guard: a tool call whose path leaves the repository asks the user, or is refused with safe mode off.
* [payload](payload/index.md) - Reads hook payloads for the guards: which repository a call belongs to, which project the session belongs to, the command or file it names, and what kind of tool made it.
* [roles](roles/index.md) - Role enforcement in orchestrator mode: the orchestrator inspects and judges, executors write only inside the scope of their brief.
* [roles_shell](roles_shell/index.md) - Shell policies of orchestrator mode: an allowlist of inspection commands for the orchestrator and a denylist of the commands executors may not run.
* [security_guard](security_guard/index.md) - PreToolUse security guard: asks before destructive shell commands, protects secret files and generated Godot metadata, and keeps its own configuration out of the agent's reach.
* [shell](shell/index.md) - Shell command inspection shared by the hook guards: a quote-aware lexer, wrapper expansion, and the rules for destructive, cloud, infrastructure, container, SQL, and secret-file operations.
