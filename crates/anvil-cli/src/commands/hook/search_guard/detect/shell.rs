//! Shell commands: `rg`, `grep`, `git grep`, `anvil grep`, ... searching the repository, the same
//! searchers fed a file list (`find | xargs grep`, `find -exec grep`, `gci | sls`), and the `anvil`
//! and file-reading commands that consult the graph or docs.

use std::path::Path;

use super::super::super::roles_shell::{AnvilArgs, anvil_subcommand, is_inspector};
use super::super::super::shell::command_name;
use super::super::super::shell::expand::{Invocation, expand, is_wrapper};
use super::super::super::shell::git::split_git_subcommand;
use super::super::super::shell::writes::raw_writes;
use super::{Call, is_docs_path, query_of_pattern, search_call, terms_of};

/// Programs that print a file's content; reading a concept this way consults the docs.
const READERS: &[&str] =
    &["cat", "head", "tail", "less", "more", "bat", "type", "get-content", "gc"];
/// Programs searching text with a `pattern [path...]` command line.
const PATTERN_SEARCHERS: &[&str] = &["rg", "grep", "egrep", "fgrep", "ag", "ack", "tgrep"];
/// Commands that list files: `Get-ChildItem` and its aliases (which pipe file objects whose content
/// `Select-String` searches) and `ls`/`dir` in any shell.
const ITEM_LISTERS: &[&str] = &["get-childitem", "gci", "dir", "ls", "get-item", "gi"];
/// `Get-ChildItem` switches; every other `-Parameter` takes a value.
const ITEM_SWITCHES: &[&str] = &[
    "-recurse",
    "-r",
    "-file",
    "-directory",
    "-force",
    "-name",
    "-hidden",
    "-readonly",
    "-system",
    "-followsymlink",
];
/// Actions of `find` that run a command on each file found.
const FIND_EXEC: &[&str] = &["-exec", "-execdir", "-ok", "-okdir"];
/// Options of `fd` that run a command on the files found.
const FD_EXEC: &[&str] = &["-x", "--exec", "-X", "--exec-batch"];
/// Options of the searchers above that take their value as the next word.
const VALUE_FLAGS: &[&str] = &[
    "-A",
    "-B",
    "-C",
    "-m",
    "-g",
    "-t",
    "-T",
    "-j",
    "-d",
    "-D",
    "-f",
    "-M",
    "--glob",
    "--iglob",
    "--type",
    "--type-not",
    "--threads",
    "--max-count",
    "--max-depth",
    "--maxdepth",
    "--file",
    "--include",
    "--exclude",
    "--exclude-dir",
    "--include-dir",
    "--context",
    "--after-context",
    "--before-context",
    "--color",
    "--colour",
    "--sort",
    "--sortr",
    "--max-columns",
    "--pre",
    "--ignore-file",
    "--max-matches",
    "--max-per-file",
    "--max-tokens",
    "--backend",
];
/// `Select-String` switches; every other `-Parameter` takes a value.
const PS_SWITCHES: &[&str] =
    &["-simplematch", "-casesensitive", "-list", "-quiet", "-allmatches", "-notmatch", "-raw"];
const PS_PATH_PARAMS: &[&str] = &["-path", "-literalpath"];

/// `git` subcommands that only show something.
const GIT_LOOKS: &[&str] =
    &["grep", "log", "show", "diff", "status", "blame", "ls-files", "ls-tree", "rev-parse"];

/// Classifies a command line: a consultation anywhere wins, else the first repository search.
pub fn classify(root: &Path, cmd: &str) -> Call {
    let mut search = Call::Other;
    let invocations = expand(cmd).invocations;
    for inv in &invocations {
        if let Some(terms) = consult_terms(inv) {
            return Call::Consult(terms);
        }
        if matches!(search, Call::Other) {
            search = search_of(root, inv);
        }
    }
    if let Call::Search(call) = &mut search {
        call.does_more = invocations.iter().any(|inv| !only_looks(inv));
    }
    search
}

/// The invocation shows files or text and changes nothing.
fn only_looks(inv: &Invocation) -> bool {
    let name = inv.name.as_str();
    if !raw_writes(inv).is_empty() || !inv.code.is_empty() {
        return false;
    }
    let runs = |options: &[&str]| {
        let at = inv.args.iter().position(|a| options.contains(&a.as_str()));
        at.and_then(|at| inv.args.get(at + 1)).map(|program| command_name(program))
    };
    match name {
        "" => true,
        "find" => {
            !inv.args.iter().any(|a| a == "-delete" || a.starts_with("-fprint"))
                && runs(FIND_EXEC).is_none_or(|program| is_inspector(&program, &[]))
        }
        "fd" | "fdfind" => runs(FD_EXEC).is_none_or(|program| is_inspector(&program, &[])),
        "git" => split_git_subcommand(&inv.args).is_none_or(|(sub, _)| GIT_LOOKS.contains(&sub)),
        "anvil" => matches!(anvil_subcommand(&inv.args), AnvilArgs::Sub("grep" | "run", _)),
        "sed" | "awk" | "ag" | "ack" | "tgrep" | "findstr" | "bat" => true,
        // `anvil run -- rg x` also expands to its own subcommand.
        "run" => inv.args.first().is_some_and(|a| a == "--"),
        // What the inner shell runs is judged on its own.
        "bash" | "sh" | "zsh" | "dash" | "cmd" | "powershell" | "pwsh" => {
            inv.args.iter().any(|a| {
                let flag = a.to_ascii_lowercase();
                matches!(flag.as_str(), "/c" | "-command")
                    || flag.starts_with("-") && flag.ends_with('c')
            })
        }
        name => is_inspector(name, &inv.args) || is_wrapper(inv),
    }
}

/// The terms looked up by `anvil search|graph|context|docs search` (its arguments), or an empty
/// list for reading a file under `.harness/docs/`; `None` when the command consults nothing.
fn consult_terms(inv: &Invocation) -> Option<Vec<String>> {
    if inv.name == "anvil" {
        return match anvil_subcommand(&inv.args) {
            AnvilArgs::Sub(sub, rest)
                if matches!(sub, "search" | "graph" | "context")
                    || (sub == "docs" && rest.first().is_some_and(|a| a == "search")) =>
            {
                let words: Vec<&str> =
                    rest.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
                Some(terms_of(&words.join(" ")))
            }
            _ => None,
        };
    }
    (READERS.contains(&inv.name.as_str()) && inv.args.iter().any(|a| is_docs_path(a)))
        .then(Vec::new)
}

/// A searcher reading files: named on its command line, redirected into it (`< file`), or listed
/// by the command that feeds it. Text piped from another command (`cargo test | grep ok`) is not.
fn search_of(root: &Path, inv: &Invocation) -> Call {
    let name = inv.name.as_str();
    if matches!(name, "find" | "fd" | "fdfind") {
        return exec_search(root, name, &inv.args);
    }
    let Some((Some(pattern), mut paths)) = operands(name, &inv.args) else {
        return Call::Other;
    };
    match piped_files(inv) {
        Some(listed) => paths.extend(listed),
        None if inv.fed_by_pipe || !inv.stdin_text.is_empty() => return Call::Other,
        None => {}
    }
    paths.extend(inv.inputs.iter().cloned());
    search_call(root, &query_of_pattern(&pattern), &paths)
}

/// The pattern and paths of a searcher's command line; `None` for programs that do not search.
fn operands(name: &str, args: &[String]) -> Option<Operands> {
    match name {
        "git" => split_git_subcommand(args)
            .filter(|(sub, _)| *sub == "grep")
            .map(|(_, rest)| posix(name, rest)),
        "anvil" => match anvil_subcommand(args) {
            AnvilArgs::Sub("grep", rest) => Some(posix(name, rest)),
            _ => None,
        },
        "findstr" => Some(findstr(args)),
        "select-string" | "sls" => Some(select_string(args)),
        _ if PATTERN_SEARCHERS.contains(&name) => Some(posix(name, args)),
        _ => None,
    }
}

/// `find <roots> ... -exec grep <pattern> {} +` or `fd ... -x rg <pattern>`: the searcher reads the
/// files found under the roots.
fn exec_search(root: &Path, name: &str, args: &[String]) -> Call {
    let actions = if name == "find" { FIND_EXEC } else { FD_EXEC };
    let Some(at) = args.iter().position(|a| actions.contains(&a.as_str())) else {
        return Call::Other;
    };
    let command: Vec<String> = args[at + 1..]
        .iter()
        .take_while(|a| !matches!(a.as_str(), ";" | "\\;" | "+"))
        .filter(|a| !a.contains("{}"))
        .cloned()
        .collect();
    let Some((program, rest)) = command.split_first() else {
        return Call::Other;
    };
    match operands(&command_name(program), rest) {
        Some((Some(pattern), mut paths)) => {
            paths.extend(listed_paths(name, &args[..at]).unwrap_or_default());
            search_call(root, &query_of_pattern(&pattern), &paths)
        }
        _ => Call::Other,
    }
}

/// The files a searcher reads from its pipe when the pipe carries a file list instead of text: the
/// names `xargs` passes, or the file objects `Get-ChildItem` sends `Select-String`.
fn piped_files(inv: &Invocation) -> Option<Vec<String>> {
    let producer = inv.piped_from.as_ref();
    if inv.file_names_from_stdin {
        let listed = producer.and_then(|(name, args)| listed_paths(name, args));
        return Some(listed.unwrap_or_default());
    }
    let (name, args) = producer?;
    let reads_items = matches!(inv.name.as_str(), "select-string" | "sls")
        && ITEM_LISTERS.contains(&name.as_str());
    reads_items.then(|| listed_paths(name, args).unwrap_or_default())
}

/// The directories or files a file lister walks (`.` when it names none); `None` for a program
/// that does not list files.
fn listed_paths(name: &str, args: &[String]) -> Option<Vec<String>> {
    let paths = match name {
        "find" => starting_points(args),
        "fd" | "fdfind" => args.iter().filter(|a| !a.starts_with('-')).skip(1).cloned().collect(),
        "git" => split_git_subcommand(args)
            .filter(|(sub, _)| *sub == "ls-files")
            .map(|(_, rest)| rest.iter().filter(|a| !a.starts_with('-')).cloned().collect())?,
        "rg" if args.iter().any(|a| a == "--files") => posix(name, args).1,
        _ if ITEM_LISTERS.contains(&name) => item_paths(args),
        _ => return None,
    };
    Some(if paths.is_empty() { vec![".".to_owned()] } else { paths })
}

/// The starting points of `find`: the words before its first test or action.
fn starting_points(args: &[String]) -> Vec<String> {
    args.iter()
        .skip_while(|a| matches!(a.as_str(), "-H" | "-L" | "-P"))
        .take_while(|a| !a.starts_with('-') && !matches!(a.as_str(), "(" | "\\(" | "!" | ")"))
        .cloned()
        .collect()
}

/// The paths `Get-ChildItem` (or `ls`, `dir`) lists: its `-Path` values, else its first positional
/// word.
fn item_paths(args: &[String]) -> Vec<String> {
    let parsed = PsArgs::parse(args, ITEM_SWITCHES);
    let paths = parsed.values(PS_PATH_PARAMS);
    if paths.is_empty() { parsed.positional.into_iter().take(1).collect() } else { paths }
}

/// `(pattern, paths)`; the pattern is `None` when the command lists files instead of searching.
type Operands = (Option<String>, Vec<String>);

/// Splits a `grep`/`rg`-style command line into its pattern and path operands.
fn posix(name: &str, args: &[String]) -> Operands {
    let mut explicit: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut lists_files = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--" {
            positional.extend(iter.by_ref().cloned());
        } else if arg == "--files" || arg == "--type-list" {
            lists_files = true;
        } else if let Some(value) = arg.strip_prefix("--regexp=") {
            explicit = Some(value.to_owned());
        } else if arg == "--regexp" || arg == "-e" || ends_cluster_with(arg, 'e') {
            explicit = iter.next().cloned().or(explicit);
        } else if let Some(value) =
            arg.strip_prefix("-e").filter(|v| !v.is_empty() && !arg.starts_with("--"))
        {
            explicit = Some(value.to_owned());
        } else if takes_value(name, arg) {
            iter.next();
        } else if !arg.starts_with('-') || arg == "-" {
            positional.push(arg.clone());
        }
    }
    if lists_files {
        return (None, positional);
    }
    match explicit {
        Some(pattern) => (Some(pattern), positional),
        None if positional.is_empty() => (None, positional),
        None => (Some(positional.remove(0)), positional),
    }
}

/// A short cluster such as `-rne` whose last letter is the `-e` option.
fn ends_cluster_with(arg: &str, letter: char) -> bool {
    arg.len() > 2
        && arg.starts_with('-')
        && !arg.starts_with("--")
        && arg.ends_with(letter)
        && arg[1..].chars().all(|c| c.is_ascii_alphabetic())
}

fn takes_value(name: &str, arg: &str) -> bool {
    if arg.contains('=') {
        return false;
    }
    if name == "rg" && matches!(arg, "-r" | "--replace" | "-E" | "--encoding") {
        return true;
    }
    if VALUE_FLAGS.contains(&arg) {
        return true;
    }
    // A short cluster such as `-nA` whose last letter takes the next word as its value.
    arg.len() > 2
        && arg.starts_with('-')
        && !arg.starts_with("--")
        && arg[1..].chars().all(|c| c.is_ascii_alphabetic())
        && arg.chars().last().is_some_and(|c| {
            matches!(c, 'A' | 'B' | 'C' | 'm' | 'g' | 't' | 'T' | 'j' | 'd' | 'f' | 'M')
        })
}

/// `findstr [/flags] pattern [files]`; `/C:text` carries the pattern inside the flag.
fn findstr(args: &[String]) -> Operands {
    let mut explicit: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    for arg in args {
        let lower = arg.to_ascii_lowercase();
        if let Some(text) = lower.strip_prefix("/c:").map(|_| arg[3..].to_owned()) {
            explicit = Some(text);
        } else if is_findstr_flag(arg) {
            continue;
        } else {
            positional.push(arg.clone());
        }
    }
    match explicit {
        Some(pattern) => (Some(pattern), positional),
        None if positional.is_empty() => (None, positional),
        None => (Some(positional.remove(0)), positional),
    }
}

/// `/S`, `/I`, `/N`, `/D:dirs`; a longer slash word is a path such as `/tmp/x`.
fn is_findstr_flag(arg: &str) -> bool {
    arg.starts_with('/') && (arg.len() == 2 || arg.get(2..3) == Some(":"))
}

/// `Select-String [-Pattern] pattern [[-Path] path] [-Switch] [-Parameter value]`.
fn select_string(args: &[String]) -> Operands {
    let parsed = PsArgs::parse(args, PS_SWITCHES);
    let mut positional = parsed.positional.iter().cloned();
    let pattern = parsed.value("-pattern").or_else(|| positional.next());
    let mut paths = parsed.values(PS_PATH_PARAMS);
    paths.extend(positional.flat_map(|v| v.split(',').map(str::to_owned).collect::<Vec<_>>()));
    (pattern, paths)
}

/// A PowerShell command line: `-Parameter value` pairs (lowercased names) and positional words.
struct PsArgs {
    named: Vec<(String, String)>,
    positional: Vec<String>,
}

impl PsArgs {
    /// Every `-Parameter` not in `switches` takes the next word as its value.
    fn parse(args: &[String], switches: &[&str]) -> Self {
        let mut parsed = Self { named: Vec::new(), positional: Vec::new() };
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            let lower = arg.to_ascii_lowercase();
            if !lower.starts_with('-') || arg == "-" {
                parsed.positional.push(arg.clone());
            } else if !switches.contains(&lower.as_str())
                && let Some(value) = iter.next()
            {
                parsed.named.push((lower, value.clone()));
            }
        }
        parsed
    }

    /// The last value given to `name`.
    fn value(&self, name: &str) -> Option<String> {
        self.named.iter().rev().find(|(key, _)| key == name).map(|(_, value)| value.clone())
    }

    /// The comma-separated values given to any of `names`, in order.
    fn values(&self, names: &[&str]) -> Vec<String> {
        self.named
            .iter()
            .filter(|(key, _)| names.contains(&key.as_str()))
            .flat_map(|(_, value)| value.split(',').map(str::to_owned).collect::<Vec<_>>())
            .collect()
    }
}
