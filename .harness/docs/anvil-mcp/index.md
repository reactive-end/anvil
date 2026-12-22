---
okf_version: "0.3"
---

# Subdirectories

* [protocol](protocol/index.md) - MCP lifecycle for both protocol eras (legacy initialize and stateless 2026-07-28), tool dispatch, and the tasks extension that runs check in the background.
* [proxy](proxy/index.md) - Code Mode proxy gateway: wraps external stdio MCP servers behind `proxy_search` and `proxy_exec`, so agents reach many tools without loading every schema.
* [search_cascade](search_cascade/index.md) - The lookup cascade behind `anvil search`, the MCP `search` tool, and the PreToolUse search guard: code graph first, then the living docs, then grep only when needed.
* [tools_tasks](tools_tasks/index.md) - The task_* MCP tools: start, update, finish, record, skip, resume, list and read the tasks of the ledger.
* [transport](transport/index.md) - Buffered stdio JSON-RPC 2.0: reads newline-delimited or Content-Length frames with a size limit and answers a broken one without ending the server.
