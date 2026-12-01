---
okf_version: "0.3"
---

# Subdirectories

* [cli](cli/index.md) - The `clap` definition of the `anvil` command line: top-level commands and the nested subcommands grouped by area.
* [commands](commands/index.md) - One module per `anvil` subcommand plus the hook entry points: thin wiring from parsed arguments to the domain crates.
* [daemon](daemon/index.md) - Resident local daemon that keeps the code graph hot in memory and answers the CLI over newline-delimited JSON on TCP.
* [ui](ui/index.md) - Terminal presentation for the CLI: colours with TTY and `NO_COLOR` detection, cards, the Braille anvil banner, and the interactive prompts of `anvil init`.
