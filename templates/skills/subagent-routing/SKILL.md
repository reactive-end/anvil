---
name: subagent-routing
description: When handing work to a subagent pays for itself, and the context packet that work needs.
---

# Subagent Routing

Doing the work yourself is the default. A subagent starts without what you know, so every handoff costs a brief, a report, and whatever both leave out. Delegate when that buys something:

| Work | Route | Why |
| :--- | :--- | :--- |
| Independent pieces that can run at the same time (one pattern over many files, tests from an existing template) | Subagents, a smaller model if it is enough | The pattern is fixed and tests catch drift; the time saved is real. |
| Reading or searching widely for one conclusion | Subagent | The raw files stay out of your context. |
| A review that should not lean on your own reasoning | Subagent, given the code and not your verdict | A fresh reader finds what you explained away. |
| A few edits, or a lookup whose target you know | Yourself | Starting an agent costs more than the work. |
| Design decisions, shared contracts, debugging across modules | Yourself | They need the whole picture. |

## The Context Packet

`anvil context pack <files or symbols>` (MCP `context_pack`) builds most of it. A packet that works on its own has:

1. **Goal and scope**: the outcome, the exact files it may change, and what to leave alone.
2. **Signatures and edges** it has to respect, or the file whose pattern it follows; not whole files, and not this conversation.
3. **Memories** that apply (`mem_get`), when `mem_search` found any.
4. **The command that proves it**: `anvil run -- <test>` or `anvil check --scope <paths>`.

Check the result with that command before you build on it: a subagent's report is a claim.
