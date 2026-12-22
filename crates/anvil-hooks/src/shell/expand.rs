//! Flattens wrappers, nested shells, and substitutions into the invocations a command would run.

use std::collections::HashMap;

use super::command_name;
use super::git::split_git_subcommand;
use super::lex::{Script, Segment, parse, parse_posix};
use download::{evaluates_download, producer_downloads, runs_download, substitutes_download};
use inline::{Spawned, interpreter_code, is_interpreter, spawned_commands};

mod download;
mod inline;

pub use inline::{starts_programs, string_literals};

const MAX_DEPTH: usize = 6;

const SHELLS: &[&str] = &["bash", "sh", "zsh", "dash", "ksh", "fish", "tcsh", "csh", "ash"];
const POWERSHELLS: &[&str] = &["powershell", "pwsh"];
const EVALUATORS: &[&str] = &["eval", "iex", "invoke-expression"];
const KEYWORDS: &[&str] = &["if", "then", "else", "elif", "do", "while", "until", "!"];
const WRAPPERS: &[&str] = &[
    "sudo",
    "doas",
    "gsudo",
    "su",
    "env",
    "command",
    "builtin",
    "exec",
    "nohup",
    "time",
    "timeout",
    "gtimeout",
    "nice",
    "ionice",
    "stdbuf",
    "setsid",
    "xargs",
    "parallel",
    "busybox",
    "watch",
    "wsl",
    "ssh",
    "npx",
    "bunx",
    "script",
    "chroot",
    "start",
    "start-process",
    "runas",
    "strace",
];
/// Options of the package runners that take their value as the next word.
const RUNNER_VALUE_FLAGS: &[&str] = &[
    "-p",
    "--package",
    "-c",
    "--call",
    "--node-options",
    "--registry",
    "--cache",
    "--userconfig",
    "--shell",
    "-w",
    "--workspace",
];
const SCRIPT_ARG_WRAPPERS: &[&str] = &["su", "wsl", "ssh", "watch", "parallel", "script"];
const PRINTERS: &[&str] = &["echo", "printf", "write-output", "write-host"];
const SEARCHERS: &[&str] = &["rg", "grep", "egrep", "fgrep", "select-string", "sls", "findstr"];

/// A single program invocation reachable from the inspected command text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Invocation {
    pub name: String,
    /// Arguments after the program name.
    pub args: Vec<String>,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub stdin_text: Vec<String>,
    /// Operands arrive through a pipe or `xargs` and cannot be inspected.
    pub fed_by_pipe: bool,
    /// Output is consumed by a pipe or file instead of reaching the terminal.
    pub captured_out: bool,
    /// How many nested scripts (`bash -c`, substitutions) deep the invocation sits; `0` is the
    /// command line itself.
    pub depth: usize,
    /// The shells around the invocation other than the command line's own: subshells and nested
    /// scripts, outermost first. A `cd` in one of them ends with it.
    pub scope: Vec<usize>,
    /// The program, with its arguments, whose output this invocation reads through a pipe.
    pub piped_from: Option<(String, Vec<String>)>,
    /// Operands are file names read from stdin, as `xargs` passes them.
    pub file_names_from_stdin: bool,
    /// Source this invocation passes to a language interpreter.
    pub code: Vec<String>,
    /// Read off the words after a wrapper, whose own operands may have been taken for a program:
    /// `sudo -u bob ls` gives both `bob` and `ls`.
    pub wrapped: bool,
}

/// Everything discovered while expanding a command.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expansion {
    pub invocations: Vec<Invocation>,
    /// Source passed inline to a language interpreter (`python -c`, `node -e`, heredocs).
    pub inline_code: Vec<String>,
    /// Reason the command cannot be inspected and needs human confirmation.
    pub opaque: Option<&'static str>,
    /// How many shells were opened so far, to number each one.
    shells: usize,
}

/// Where a script runs: how deep it is nested, and the shells around it.
#[derive(Debug, Clone, Default)]
struct Place {
    depth: usize,
    scope: Vec<usize>,
}

impl Place {
    /// A script `inv` runs in a shell of its own (`bash -c`, `$(...)`).
    fn own_shell(inv: &Invocation, out: &mut Expansion) -> Self {
        Self { depth: inv.depth, scope: inv.scope.clone() }.child(out)
    }

    /// A script evaluated in the shell `inv` runs in (`eval`), whose directory it can change.
    fn same_shell(inv: &Invocation) -> Self {
        Self { depth: inv.depth + 1, scope: inv.scope.clone() }
    }

    fn child(&self, out: &mut Expansion) -> Self {
        out.shells += 1;
        let mut scope = self.scope.clone();
        scope.push(out.shells);
        Self { depth: self.depth + 1, scope }
    }
}

/// Returns `true` for commands whose arguments are inert text rather than executed operands.
pub fn is_inert_text_command(name: &str, args: &[String]) -> bool {
    PRINTERS.contains(&name)
        || SEARCHERS.contains(&name)
        || (name == "git"
            && split_git_subcommand(args).is_some_and(|(sub, _)| matches!(sub, "commit" | "grep")))
}

/// Returns `true` for pattern-searching commands whose first operand is a pattern.
pub fn is_search_command(name: &str) -> bool {
    SEARCHERS.contains(&name)
}

/// Wrappers that run the rest of their arguments as the program.
const PREFIX_WRAPPERS: &[&str] = &[
    "sudo", "doas", "gsudo", "env", "command", "builtin", "exec", "nohup", "time", "nice",
    "ionice", "stdbuf", "setsid", "busybox", "timeout", "gtimeout", "strace", "chroot", "script",
];

/// Shell variables assigned earlier in the same script (`a=anvil; $a guard ...`).
type Variables = HashMap<String, String>;

/// Expands `cmd` into every invocation it would launch.
pub fn expand(cmd: &str) -> Expansion {
    expand_top(&parse(cmd), Dialect::Any)
}

/// [`expand`] for a command line a POSIX shell runs (Claude Code's `Bash` tool): `\"` inside double
/// quotes is an escaped quote there, never the end of the string as in PowerShell. Nested scripts
/// keep the cautious reading, since one may run in PowerShell.
pub fn expand_posix(cmd: &str) -> Expansion {
    expand_top(&parse_posix(cmd), Dialect::Any)
}

/// [`expand`] for the shell the tool named `tool` runs its commands in.
pub fn expand_for_tool(tool: &str, cmd: &str) -> Expansion {
    match tool {
        "Bash" => expand_posix(cmd),
        "PowerShell" => expand_powershell(cmd),
        _ => expand(cmd),
    }
}

/// [`expand`] for a command line PowerShell runs (Claude Code's `PowerShell` tool).
pub fn expand_powershell(cmd: &str) -> Expansion {
    let mut out = expand_top(&parse(cmd), Dialect::PowerShell);
    if invokes_variable(cmd) {
        out.opaque.get_or_insert(DYNAMIC_PROGRAM);
    }
    out
}

/// What a command line that starts with `$name` means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialect {
    /// Any shell, POSIX included: `$cmd args` runs the program the variable names.
    Any,
    /// PowerShell: `$_.Name -like 'x'` is an expression; only `& $x` and `. $x` run a variable.
    PowerShell,
}

const DOWNLOADED_CODE: &str = "running downloaded code";
const DYNAMIC_PROGRAM: &str = "running a program named by a variable that cannot be inspected";

fn expand_top(script: &Script, dialect: Dialect) -> Expansion {
    let mut out = Expansion::default();
    expand_parsed(script, &Place::default(), &mut out, dialect);
    if evaluates_download(&out.invocations) || runs_download(&out.invocations) {
        out.opaque.get_or_insert(DOWNLOADED_CODE);
    }
    out
}

fn expand_script(cmd: &str, place: &Place, out: &mut Expansion) {
    expand_parsed(&parse(cmd), place, out, Dialect::Any);
}

/// A script PowerShell runs (`powershell -Command`, `iex`): a variable it runs is caught by its
/// call operator instead of by the first word of a statement.
fn expand_powershell_script(cmd: &str, place: &Place, out: &mut Expansion) {
    if invokes_variable(cmd) {
        out.opaque.get_or_insert(DYNAMIC_PROGRAM);
    }
    expand_parsed(&parse(cmd), place, out, Dialect::PowerShell);
}

/// `& $x` or `. $x`: PowerShell's call and dot-source operators running what a variable names.
fn invokes_variable(script: &str) -> bool {
    let chars: Vec<char> = script.chars().collect();
    let starts_statement =
        |i: usize| i == 0 || chars[i - 1].is_whitespace() || "|;{(=".contains(chars[i - 1]);
    chars.iter().enumerate().any(|(i, &c)| {
        let after = chars.get(i + 1).copied();
        let operator = (c == '&' && after.is_some_and(|n| n.is_whitespace() || n == '$'))
            || (c == '.' && after.is_some_and(char::is_whitespace));
        operator
            && starts_statement(i)
            && chars[i + 1..].iter().find(|ch| !ch.is_whitespace()) == Some(&'$')
    })
}

fn expand_parsed(script: &Script, place: &Place, out: &mut Expansion, dialect: Dialect) {
    if place.depth > MAX_DEPTH {
        out.opaque.get_or_insert("running deeply nested shell code that cannot be inspected");
        return;
    }
    let subshells = subshell_places(script, place, out);
    let mut vars = Variables::default();
    let mut previous: Option<&Segment> = None;
    let mut in_block = false;
    for (idx, seg) in script.segments.iter().enumerate() {
        let here = seg.subshells.last().and_then(|id| subshells.get(id)).unwrap_or(place);
        expand_nested(script, |of| of == idx, here, out);
        record_assignments(seg, &mut vars);
        let producer = previous.filter(|_| seg.piped_in || in_block);
        expand_segment(seg, producer, here, &vars, out, dialect);
        // `list | % { rm $_ }`: the block reads what was piped into `ForEach-Object`.
        in_block = seg.piped_in && opens_each_block(seg);
        if !in_block {
            previous = Some(seg);
        }
    }
    expand_nested(script, |of| of >= script.segments.len(), place, out);
}

fn opens_each_block(seg: &Segment) -> bool {
    let [only] = seg.args.as_slice() else { return false };
    only == "%" || only.eq_ignore_ascii_case("foreach-object")
}

/// Expands the substitutions of the segments `belongs` accepts, in the directory they run in.
fn expand_nested(
    script: &Script,
    belongs: impl Fn(usize) -> bool,
    place: &Place,
    out: &mut Expansion,
) {
    for (nested, _) in script.nested.iter().zip(&script.nested_in).filter(|(_, of)| belongs(**of)) {
        let inner = place.child(out);
        expand_script(nested, &inner, out);
    }
}

/// Where the commands of each `( ... )` of `script` run: the same depth, a shell of their own.
fn subshell_places(script: &Script, place: &Place, out: &mut Expansion) -> HashMap<usize, Place> {
    let mut places: HashMap<usize, Place> = HashMap::new();
    for seg in &script.segments {
        let mut around = place.clone();
        for id in &seg.subshells {
            let inner = places
                .entry(*id)
                .or_insert_with(|| Place { depth: place.depth, ..around.child(out) })
                .clone();
            around = inner;
        }
    }
    places
}

/// Remembers the `NAME=value` words of a segment that only assigns variables.
fn record_assignments(seg: &Segment, vars: &mut Variables) {
    if !strip_prelude(&seg.args).is_empty() {
        return;
    }
    for word in &seg.args {
        if let Some((key, value)) = word.split_once('=')
            && is_env_assignment(word)
        {
            vars.insert(key.to_owned(), value.to_owned());
        }
    }
}

/// Replaces a program word that is only a variable (`$a`, `${a}`) with its assigned value.
fn resolve_variable(head: &str, vars: &Variables) -> String {
    let name = head
        .strip_prefix("${")
        .and_then(|rest| rest.strip_suffix('}'))
        .or_else(|| head.strip_prefix('$'));
    name.and_then(|n| vars.get(n)).cloned().unwrap_or_else(|| head.to_owned())
}

/// `true` when the program is chosen at run time (`$cmd`, `$(...)`) and cannot be inspected.
/// PowerShell assignments (`$x = ...`) and paths under a variable (`$env:ProgramFiles\git.exe`)
/// are not.
fn is_dynamic_program(head: &str, args: &[String]) -> bool {
    let assigns = head.contains('=')
        || args.first().is_some_and(|a| a.starts_with('=') || (a.len() == 2 && a.ends_with('=')));
    !assigns && command_name(head).starts_with('$')
}

/// The program name with POSIX backslash and PowerShell backtick escapes removed (`r\m` runs
/// `rm`), when it differs from the name read as a Windows path.
fn unescaped_name(head: &str, name: &str) -> Option<String> {
    if !head.contains(['\\', '`']) || head.contains([':', '/']) {
        return None;
    }
    let alt = command_name(&head.replace(['\\', '`'], ""));
    (alt != name && !alt.is_empty()).then_some(alt)
}

/// The invocation and, behind prefix wrappers (`sudo`, `env`, ...), every word that could be the
/// program they start, whatever the arity of the wrapper's own options.
fn behind_prefix_wrappers(inv: &Invocation) -> Vec<Invocation> {
    let mut found = vec![inv.clone()];
    if !PREFIX_WRAPPERS.contains(&inv.name.as_str()) {
        return found;
    }
    for (idx, word) in inv.args.iter().enumerate() {
        if word.starts_with('-') || is_env_assignment(word) {
            continue;
        }
        let inner = Invocation {
            name: command_name(word),
            args: inv.args[idx + 1..].to_vec(),
            ..inv.clone()
        };
        found.extend(behind_prefix_wrappers(&inner));
    }
    found
}

/// The program a segment runs, past variable assignments and shell keywords, with its arguments.
fn program_of(seg: &Segment) -> Option<(String, Vec<String>)> {
    let (head, args) = strip_prelude(&seg.args).split_first()?;
    Some((command_name(head), args.to_vec()))
}

fn expand_segment(
    seg: &Segment,
    producer: Option<&Segment>,
    place: &Place,
    vars: &Variables,
    out: &mut Expansion,
    dialect: Dialect,
) {
    let mut inv = Invocation {
        inputs: seg.inputs.clone(),
        outputs: seg.outputs.clone(),
        stdin_text: seg.stdin_text.clone(),
        fed_by_pipe: seg.piped_in || producer.is_some(),
        captured_out: seg.captured_out || place.depth > 0,
        depth: place.depth,
        scope: place.scope.clone(),
        piped_from: producer.and_then(program_of),
        ..Invocation::default()
    };
    if let Some(text) = producer.and_then(printed_text) {
        inv.stdin_text.push(text);
    }
    let Some((head, args)) = strip_prelude(&seg.args).split_first() else {
        out.invocations.push(inv);
        return;
    };
    let head = resolve_variable(head, vars);
    if dialect == Dialect::Any && is_dynamic_program(&head, args) {
        out.opaque.get_or_insert(DYNAMIC_PROGRAM);
    }
    inv.name = command_name(&head);
    inv.args = args.to_vec();
    let downloaded = producer.is_some_and(producer_downloads);
    let reads_stdin =
        behind_prefix_wrappers(&inv).iter().any(|i| reads_program_from_stdin(i, downloaded));
    if seg.piped_in && reads_stdin {
        out.opaque.get_or_insert("piping content into a shell or interpreter");
    }
    if let Some(alt) = unescaped_name(&head, &inv.name) {
        expand_invocation(Invocation { name: alt, ..inv.clone() }, out);
    }
    expand_invocation(inv, out);
}

fn expand_invocation(mut inv: Invocation, out: &mut Expansion) {
    inv.code = interpreter_code(&inv);
    let name = inv.name.as_str();
    let runs_code = SHELLS.contains(&name)
        || POWERSHELLS.contains(&name)
        || EVALUATORS.contains(&name)
        || matches!(name, "source" | ".")
        || is_interpreter(name);
    if runs_code && inv.args.iter().any(|a| substitutes_download(a)) {
        out.opaque.get_or_insert(DOWNLOADED_CODE);
    }
    if SHELLS.contains(&name) {
        for text in &inv.stdin_text {
            let inner = Place::own_shell(&inv, out);
            expand_script(text, &inner, out);
        }
    }
    if is_encoded_powershell(&inv) {
        out.opaque.get_or_insert("running an encoded PowerShell command");
    }
    if let Some(script) = inline_script(&inv) {
        let inner = if EVALUATORS.contains(&name) {
            Place::same_shell(&inv)
        } else {
            Place::own_shell(&inv, out)
        };
        if POWERSHELLS.contains(&name) || matches!(name, "iex" | "invoke-expression") {
            expand_powershell_script(&script, &inner, out);
        } else {
            expand_script(&script, &inner, out);
        }
    }
    for source in &inv.code {
        for spawned in spawned_commands(name, source) {
            let inner = Place::own_shell(&inv, out);
            expand_spawned(spawned, &inner, out);
        }
    }
    out.inline_code.extend(inv.code.iter().cloned());
    if is_wrapper(&inv) {
        expand_wrapped(&inv, out);
    }
    out.invocations.push(inv);
}

/// Follows what inline source starts: a command line given as text, or a program with arguments.
fn expand_spawned(spawned: Spawned, place: &Place, out: &mut Expansion) {
    let words = match spawned {
        Spawned::Line(text) => return expand_script(&text, place, out),
        Spawned::Program(words) if place.depth <= MAX_DEPTH => words,
        Spawned::Program(_) => return,
    };
    let Some((head, args)) = words.split_first() else {
        return;
    };
    let inv = Invocation {
        name: command_name(head),
        args: args.to_vec(),
        captured_out: true,
        depth: place.depth,
        scope: place.scope.clone(),
        ..Invocation::default()
    };
    expand_invocation(inv, out);
}

/// Tries every non-flag suffix of a wrapper as the wrapped command, independent of flag arity.
fn expand_wrapped(wrapper: &Invocation, out: &mut Expansion) {
    let parses_script_args = SCRIPT_ARG_WRAPPERS.contains(&wrapper.name.as_str());
    let runner = runner_args_start(wrapper);
    let mut value_pending = false;
    for (idx, word) in wrapper.args.iter().enumerate().skip(runner.unwrap_or(0)) {
        if parses_script_args && word.contains(char::is_whitespace) {
            let inner = Place::own_shell(wrapper, out);
            expand_script(word, &inner, out);
        }
        if runner.is_some() && std::mem::take(&mut value_pending) {
            continue;
        }
        if word.starts_with('-') || is_env_assignment(word) {
            value_pending = runner.is_some() && RUNNER_VALUE_FLAGS.contains(&word.as_str());
            if runner.is_some() && (word == "-c" || word == "--call") {
                let inner = Place::own_shell(wrapper, out);
                let call = wrapper.args.get(idx + 1);
                call.into_iter().for_each(|script| expand_script(script, &inner, out));
            }
            continue;
        }
        let inner = Invocation {
            name: command_name(word),
            args: wrapper.args[idx + 1..].to_vec(),
            inputs: wrapper.inputs.clone(),
            outputs: wrapper.outputs.clone(),
            stdin_text: wrapper.stdin_text.clone(),
            fed_by_pipe: wrapper.fed_by_pipe || wrapper.name == "xargs",
            captured_out: wrapper.captured_out || wrapper.name == "anvil",
            depth: wrapper.depth,
            scope: wrapper.scope.clone(),
            piped_from: wrapper.piped_from.clone(),
            file_names_from_stdin: wrapper.file_names_from_stdin
                || matches!(wrapper.name.as_str(), "xargs" | "parallel"),
            code: Vec::new(),
            wrapped: true,
        };
        if is_wrapper(&inner) {
            continue;
        }
        let inert =
            is_inert_text_command(&inner.name, &inner.args) || starts_git(wrapper, idx, &inner);
        expand_invocation(inner, out);
        if inert || runner.is_some() {
            break;
        }
    }
}

/// Whether the word at `idx` is Git itself and not a name the wrapper takes: the account in
/// `sudo -u git rm`, or the user, host, or folder that `su`, `ssh`, and `chroot` name first.
fn starts_git(wrapper: &Invocation, idx: usize, inner: &Invocation) -> bool {
    let names_account = |flag: &String| {
        matches!(flag.as_str(), "-u" | "--user" | "-U" | "--other-user" | "-g" | "--group")
    };
    let takes_name = matches!(wrapper.name.as_str(), "su" | "ssh" | "chroot" | "runas" | "wsl");
    inner.name == "git"
        && !takes_name
        && !idx.checked_sub(1).is_some_and(|before| names_account(&wrapper.args[before]))
}

/// Where the package starts in `npx pkg ...`, `bunx pkg ...`, `pnpm dlx pkg ...`, or `yarn dlx pkg ...`.
/// The package is the program that runs: its own arguments (`install`, `init`) are not commands.
fn runner_args_start(wrapper: &Invocation) -> Option<usize> {
    match wrapper.name.as_str() {
        "npx" | "bunx" => Some(0),
        "pnpm" | "yarn" if wrapper.args.first().is_some_and(|a| a == "dlx") => Some(1),
        _ => None,
    }
}

/// The arguments that say something about `inv` itself. A script it runs (`bash -c`, `eval`) and a
/// program it starts that only shows text (`sudo grep ...`) are expanded into invocations of their
/// own, where their words are judged for what they are.
pub fn own_arguments(inv: &Invocation) -> Vec<&str> {
    let script = inline_script(inv).unwrap_or_default();
    let shows_text = |at: &usize| {
        let name = command_name(&inv.args[*at]);
        name == "git" || is_inert_text_command(&name, &inv.args[at + 1..])
    };
    let started =
        if inv.wrapped || is_wrapper(inv) { (0..inv.args.len()).find(shows_text) } else { None };
    inv.args[..started.unwrap_or(inv.args.len())]
        .iter()
        .map(String::as_str)
        .filter(|arg| !script.contains(arg))
        .collect()
}

pub fn is_wrapper(inv: &Invocation) -> bool {
    WRAPPERS.contains(&inv.name.as_str())
        || (inv.name == "anvil" && inv.args.iter().any(|a| a == "run"))
        || runner_args_start(inv).is_some()
}

fn strip_prelude(words: &[String]) -> &[String] {
    let start = words
        .iter()
        .position(|w| !is_env_assignment(w) && !KEYWORDS.contains(&w.as_str()))
        .unwrap_or(words.len());
    &words[start..]
}

fn is_env_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(key, _)| {
        key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// What a segment prints when it is `echo`, `printf`, ..., also behind `sudo`, `env`, and the like.
fn printed_text(seg: &Segment) -> Option<String> {
    let words = strip_prelude(&seg.args);
    let at = words.iter().position(|w| PRINTERS.contains(&command_name(w).as_str()))?;
    let starts_it = at == 0 || WRAPPERS.contains(&command_name(&words[0]).as_str());
    starts_it.then(|| words[at + 1..].join(" "))
}

fn reads_program_from_stdin(inv: &Invocation, downloaded: bool) -> bool {
    let name = inv.name.as_str();
    if EVALUATORS.contains(&name) {
        return inv.args.is_empty();
    }
    let explicit_stdin = inv.args.iter().any(|a| a == "-s" || a == "-");
    let bare = explicit_stdin || inv.args.iter().all(|a| a.starts_with('-'));
    if SHELLS.contains(&name) {
        return bare && shell_script_arg(&inv.args).is_none();
    }
    if POWERSHELLS.contains(&name) {
        return explicit_stdin || inv.args.is_empty();
    }
    downloaded && is_interpreter(name) && bare
}

fn inline_script(inv: &Invocation) -> Option<String> {
    let name = inv.name.as_str();
    if EVALUATORS.contains(&name) {
        let code: Vec<&str> = inv
            .args
            .iter()
            .map(String::as_str)
            .filter(|a| !matches!(a.to_ascii_lowercase().as_str(), "-command" | "-c"))
            .collect();
        return (!code.is_empty()).then(|| code.join(" "));
    }
    if SHELLS.contains(&name) {
        return shell_script_arg(&inv.args);
    }
    if name == "cmd" {
        let idx = inv
            .args
            .iter()
            .position(|a| matches!(a.to_ascii_lowercase().as_str(), "/c" | "//c" | "/k" | "//k"))?;
        return Some(rejoin(&inv.args[idx + 1..]));
    }
    if POWERSHELLS.contains(&name) {
        return powershell_script(&inv.args);
    }
    None
}

fn shell_script_arg(args: &[String]) -> Option<String> {
    let idx = args.iter().position(|a| {
        a.len() > 1
            && a.starts_with('-')
            && a[1..].chars().all(|c| c.is_ascii_alphabetic())
            && a.contains('c')
    })?;
    args.get(idx + 1).cloned()
}

fn powershell_script(args: &[String]) -> Option<String> {
    let mut idx = 0usize;
    while let Some(arg) = args.get(idx) {
        let lower = arg.to_ascii_lowercase();
        if lower.len() > 1 && "-command".starts_with(&lower) {
            return Some(rejoin(&args[idx + 1..]));
        }
        if lower.len() > 1 && "-file".starts_with(&lower) {
            return None;
        }
        if !lower.starts_with('-') {
            return Some(rejoin(&args[idx..]));
        }
        let takes_value = ["-ex", "-ep", "-w", "-v", "-in", "-o", "-config"]
            .iter()
            .any(|flag| lower.starts_with(flag));
        idx += if takes_value { 2 } else { 1 };
    }
    None
}

fn is_encoded_powershell(inv: &Invocation) -> bool {
    POWERSHELLS.contains(&inv.name.as_str())
        && inv.args.iter().any(|a| {
            let lower = a.to_ascii_lowercase();
            lower == "-ec" || (lower.len() > 1 && "-encodedcommand".starts_with(&lower))
        })
}

fn rejoin(words: &[String]) -> String {
    if let [only] = words {
        return only.clone();
    }
    words
        .iter()
        .map(|w| {
            if w.contains(char::is_whitespace) && !w.contains('\'') {
                format!("'{w}'")
            } else {
                w.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
