//! Commands reserved for the user, and the programs known to only read the files they are given.

use super::super::super::shell::command_name;
use super::super::super::shell::expand::{Expansion, Invocation, starts_programs};
use super::super::super::shell::git::split_git_subcommand;

const GUARD_WRITERS: &[&str] = &["set", "add", "remove", "reset"];
/// Programs that only read the files named in their arguments.
const READERS: &[&str] = &[
    "cat",
    "type",
    "get-content",
    "gc",
    "head",
    "tail",
    "less",
    "more",
    "bat",
    "wc",
    "jq",
    "grep",
    "rg",
    "egrep",
    "fgrep",
    "findstr",
    "select-string",
    "sls",
    "diff",
    "cmp",
    "comm",
    "file",
    "stat",
    "ls",
    "dir",
    "get-item",
    "get-childitem",
    "gci",
    "test-path",
    "resolve-path",
    "test",
    "[",
    "[[",
    "code",
    "echo",
    "printf",
    "write-output",
    "write-host",
    "awk",
    "gawk",
    "sort",
    "uniq",
    "nl",
    "tac",
    "cut",
    "tr",
    "paste",
    "column",
    "xxd",
    "od",
    "hexdump",
    "strings",
    "base64",
    "md5sum",
    "sha1sum",
    "sha256sum",
    "get-filehash",
    "du",
    "tree",
    "realpath",
    "readlink",
    "basename",
    "dirname",
    "find",
    "fd",
    "for",
    "case",
    "export",
    "cd",
    "pushd",
    "anvil",
    "convertfrom-json",
    "read",
];
/// Programs whose writes [`raw_writes`](super::raw_writes) lists: what else they name, they read.
const KNOWN_WRITERS: &[&str] = &[
    "cp",
    "copy",
    "copy-item",
    "cpi",
    "xcopy",
    "tee",
    "touch",
    "ln",
    "rsync",
    "robocopy",
    "curl",
    "wget",
    "tar",
    "chmod",
];
/// `git` subcommands that leave the working tree alone.
const GIT_READERS: &[&str] = &[
    "diff",
    "show",
    "log",
    "status",
    "blame",
    "ls-files",
    "add",
    "grep",
    "commit",
    "rev-parse",
    "rev-list",
    "check-ignore",
    "check-attr",
    "cat-file",
    "hash-object",
    "ls-tree",
    "archive",
    "reset",
    "describe",
    "shortlog",
    "whatchanged",
    "range-diff",
    "diff-tree",
    "diff-index",
    "annotate",
];

/// Describes a command only the user may run, or `None`.
pub fn describe(expansion: &Expansion) -> Option<&'static str> {
    let runs = |check: fn(&Invocation) -> bool, phrases: &[&str]| {
        expansion.invocations.iter().any(check)
            || expansion
                .inline_code
                .iter()
                .filter(|code| starts_programs(code))
                .any(|code| phrases.iter().any(|p| mentions(code, p)))
    };
    if runs(|inv| anvil_words(inv, "docs", &["verify"]), &["anvil docs verify"]) {
        return Some("recording a human review of the documentation");
    }
    if runs(|inv| anvil_words(inv, "safe-mode", &["off"]), &["anvil safe-mode off"]) {
        return Some("turning safe mode off, which lets Anvil work without asking");
    }
    if runs(|inv| anvil_words(inv, "canary", &["remove"]), &["anvil canary remove"]) {
        return Some("removing the canary token that shows when secrets are sought");
    }
    let guard = ["anvil guard set", "anvil guard add", "anvil guard remove", "anvil guard reset"];
    if runs(|inv| anvil_words(inv, "guard", GUARD_WRITERS), &guard) {
        return Some(super::GUARD);
    }
    if runs(|inv| anvil_words(inv, "uninstall", &["anvil-cli", "anvil"]), &[]) {
        return Some(super::BINARY);
    }
    expansion.invocations.iter().any(redirects_git_hooks).then_some(super::GIT_HOOKS)
}

/// `anvil <group> <verb>`, also through `cargo run -- ...`.
fn anvil_words(inv: &Invocation, group: &str, verbs: &[&str]) -> bool {
    matches!(inv.name.as_str(), "anvil" | "cargo")
        && inv.args.windows(2).any(|w| w[0] == group && verbs.contains(&w[1].as_str()))
}

/// `git config core.hooksPath <dir>` or `--unset core.hooksPath`; reading it is fine.
fn redirects_git_hooks(inv: &Invocation) -> bool {
    let Some(("config", rest)) = split_git_subcommand(&inv.args).filter(|_| inv.name == "git")
    else {
        return false;
    };
    let Some(at) = rest.iter().position(|a| a.eq_ignore_ascii_case("core.hookspath")) else {
        return false;
    };
    let reads = rest.iter().any(|a| a.starts_with("--get") || a == "get" || a == "--list");
    let changes = rest.len() > at + 1
        || rest.iter().any(|a| matches!(a.as_str(), "--unset" | "--unset-all" | "unset"));
    changes && !reads
}

/// `code`, its whitespace collapsed and lowercased, contains `phrase`.
fn mentions(code: &str, phrase: &str) -> bool {
    code.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase().contains(phrase)
}

pub fn git_only_reads(subcommand: &str) -> bool {
    GIT_READERS.contains(&subcommand)
}

/// `true` when `inv` cannot change a file it names other than those `raw_writes` lists.
pub fn only_reads(inv: &Invocation) -> bool {
    let name = command_name(&inv.name);
    let has = |flags: &[&str]| inv.args.iter().any(|a| flags.contains(&a.as_str()));
    let in_place = || {
        inv.args
            .iter()
            .any(|a| a.starts_with("--in-place") || (a.starts_with("-i") && !a.starts_with("--")))
    };
    match name.as_str() {
        "" => true,
        "sed" | "perl" | "yq" => !in_place(),
        "awk" | "gawk" => !has(&["inplace"]),
        "find" | "fd" => !has(&["-delete", "-exec", "-execdir", "-ok", "-x", "-X", "--exec"]),
        // `python -m json.tool <in> [<out>]`.
        "python" | "python3" | "py" => {
            let operands = inv.args.iter().filter(|a| !a.starts_with('-')).count();
            inv.args.windows(2).any(|w| w[0] == "-m" && w[1] == "json.tool") && operands <= 2
        }
        name => READERS.contains(&name) || KNOWN_WRITERS.contains(&name),
    }
}
