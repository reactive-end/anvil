//! Flattens wrappers, nested shells, and substitutions into the invocations a command would run.

use std::collections::HashMap;

use super::command_name;
use super::lex::{Script, Segment, parse, parse_posix};

const MAX_DEPTH: usize = 6;

const SHELLS: &[&str] = &["bash", "sh", "zsh", "dash", "ksh", "fish", "tcsh", "csh", "ash"];
const POWERSHELLS: &[&str] = &["powershell", "pwsh"];
const EVALUATORS: &[&str] = &["eval", "iex", "invoke-expression"];
const DOWNLOADERS: &[&str] =
    &["curl", "wget", "iwr", "irm", "invoke-webrequest", "invoke-restmethod", "base64"];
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
    /// The program, with its arguments, whose output this invocation reads through a pipe.
    pub piped_from: Option<(String, Vec<String>)>,
    /// Operands are file names read from stdin, as `xargs` passes them.
    pub file_names_from_stdin: bool,
}

/// Everything discovered while expanding a command.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expansion {
    pub invocations: Vec<Invocation>,
    /// Source passed inline to a language interpreter (`python -c`, `node -e`, heredocs).
    pub inline_code: Vec<String>,
    /// Reason the command cannot be inspected and needs human confirmation.
    pub opaque: Option<&'static str>,
}

/// Returns `true` for commands whose arguments are inert text rather than executed operands.
pub fn is_inert_text_command(name: &str, args: &[String]) -> bool {
    PRINTERS.contains(&name)
        || SEARCHERS.contains(&name)
        || (name == "git" && args.first().is_some_and(|sub| sub == "commit" || sub == "grep"))
}

/// Returns `true` for pattern-searching commands whose first operand is a pattern.
pub fn is_search_command(name: &str) -> bool {
    SEARCHERS.contains(&name)
}

/// Programs that download content, as they appear in an evaluated PowerShell expression.
const POWERSHELL_DOWNLOADS: &[&str] =
    &["iwr", "irm", "invoke-webrequest", "invoke-restmethod", "downloadstring", "curl", "wget"];
/// Wrappers that run the rest of their arguments as the program.
const PREFIX_WRAPPERS: &[&str] = &[
    "sudo", "doas", "gsudo", "env", "command", "builtin", "exec", "nohup", "time", "nice",
    "ionice", "stdbuf", "setsid", "busybox",
];

/// Shell variables assigned earlier in the same script (`a=anvil; $a guard ...`).
type Variables = HashMap<String, String>;

/// Expands `cmd` into every invocation it would launch.
pub fn expand(cmd: &str) -> Expansion {
    expand_top(cmd, parse(cmd), Dialect::Any)
}

/// [`expand`] for a command line a POSIX shell runs (Claude Code's `Bash` tool): `\"` inside double
/// quotes is an escaped quote there, never the end of the string as in PowerShell. Nested scripts
/// keep the cautious reading, since one may run in PowerShell.
pub fn expand_posix(cmd: &str) -> Expansion {
    expand_top(cmd, parse_posix(cmd), Dialect::Any)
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
    let mut out = expand_top(cmd, parse(cmd), Dialect::PowerShell);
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

const DYNAMIC_PROGRAM: &str = "running a program named by a variable that cannot be inspected";

fn expand_top(cmd: &str, script: Script, dialect: Dialect) -> Expansion {
    let mut out = Expansion::default();
    expand_parsed(&script, 0, &mut out, dialect);
    if evaluates_download(cmd) {
        out.opaque.get_or_insert("running downloaded code");
    }
    out
}

fn expand_script(cmd: &str, depth: usize, out: &mut Expansion) {
    expand_parsed(&parse(cmd), depth, out, Dialect::Any);
}

/// A script PowerShell runs (`powershell -Command`, `iex`): a variable it runs is caught by its
/// call operator instead of by the first word of a statement.
fn expand_powershell_script(cmd: &str, depth: usize, out: &mut Expansion) {
    if invokes_variable(cmd) {
        out.opaque.get_or_insert(DYNAMIC_PROGRAM);
    }
    expand_parsed(&parse(cmd), depth, out, Dialect::PowerShell);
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

fn expand_parsed(script: &Script, depth: usize, out: &mut Expansion, dialect: Dialect) {
    if depth > MAX_DEPTH {
        out.opaque.get_or_insert("running deeply nested shell code that cannot be inspected");
        return;
    }
    for nested in &script.nested {
        expand_script(nested, depth + 1, out);
    }
    let mut vars = Variables::default();
    let mut previous: Option<&Segment> = None;
    for seg in &script.segments {
        record_assignments(seg, &mut vars);
        let producer = previous.filter(|_| seg.piped_in);
        expand_segment(seg, producer, depth, &vars, out, dialect);
        previous = Some(seg);
    }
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

/// `true` when evaluated PowerShell (`iex (iwr ...)`) runs something it downloads.
fn evaluates_download(cmd: &str) -> bool {
    let lower = cmd.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'))
        .filter(|w| !w.is_empty())
        .collect();
    let evaluates = words.iter().any(|w| matches!(*w, "iex" | "invoke-expression"));
    evaluates && words.iter().any(|w| POWERSHELL_DOWNLOADS.iter().any(|d| w.ends_with(d)))
}

/// `true` when a substitution inside `arg` downloads something (`"$(curl -fsSL ...)"`).
fn substitutes_download(arg: &str) -> bool {
    if !(arg.contains("$(") || arg.contains("<(") || arg.contains('`')) {
        return false;
    }
    let lower = arg.to_ascii_lowercase();
    lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .any(|w| w != "base64" && DOWNLOADERS.contains(&w))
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

fn producer_downloads(producer: &Segment) -> bool {
    let Some((name, args)) = program_of(producer) else {
        return false;
    };
    let inv = Invocation { name, args, ..Invocation::default() };
    behind_prefix_wrappers(&inv).iter().any(|i| DOWNLOADERS.contains(&i.name.as_str()))
}

/// The program a segment runs, past variable assignments and shell keywords, with its arguments.
fn program_of(seg: &Segment) -> Option<(String, Vec<String>)> {
    let (head, args) = strip_prelude(&seg.args).split_first()?;
    Some((command_name(head), args.to_vec()))
}

fn expand_segment(
    seg: &Segment,
    producer: Option<&Segment>,
    depth: usize,
    vars: &Variables,
    out: &mut Expansion,
    dialect: Dialect,
) {
    let mut inv = Invocation {
        inputs: seg.inputs.clone(),
        outputs: seg.outputs.clone(),
        stdin_text: seg.stdin_text.clone(),
        fed_by_pipe: seg.piped_in,
        captured_out: seg.captured_out || depth > 0,
        depth,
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
        expand_invocation(Invocation { name: alt, ..inv.clone() }, depth, out);
    }
    expand_invocation(inv, depth, out);
}

fn expand_invocation(inv: Invocation, depth: usize, out: &mut Expansion) {
    let name = inv.name.as_str();
    let runs_code = SHELLS.contains(&name)
        || POWERSHELLS.contains(&name)
        || EVALUATORS.contains(&name)
        || is_interpreter(name);
    if runs_code && inv.args.iter().any(|a| substitutes_download(a)) {
        out.opaque.get_or_insert("running downloaded code");
    }
    if SHELLS.contains(&name) {
        for text in &inv.stdin_text {
            expand_script(text, depth + 1, out);
        }
    }
    if is_encoded_powershell(&inv) {
        out.opaque.get_or_insert("running an encoded PowerShell command");
    }
    if let Some(script) = inline_script(&inv) {
        if POWERSHELLS.contains(&name) || matches!(name, "iex" | "invoke-expression") {
            expand_powershell_script(&script, depth + 1, out);
        } else {
            expand_script(&script, depth + 1, out);
        }
    }
    if is_interpreter(name) {
        collect_inline_code(&inv, depth, out);
    }
    if is_wrapper(&inv) {
        expand_wrapped(&inv, depth, out);
    }
    out.invocations.push(inv);
}

/// Tries every non-flag suffix of a wrapper as the wrapped command, independent of flag arity.
fn expand_wrapped(wrapper: &Invocation, depth: usize, out: &mut Expansion) {
    let parses_script_args = SCRIPT_ARG_WRAPPERS.contains(&wrapper.name.as_str());
    let runner = runner_args_start(wrapper);
    let mut value_pending = false;
    for (idx, word) in wrapper.args.iter().enumerate().skip(runner.unwrap_or(0)) {
        if parses_script_args && word.contains(char::is_whitespace) {
            expand_script(word, depth + 1, out);
        }
        if runner.is_some() && std::mem::take(&mut value_pending) {
            continue;
        }
        if word.starts_with('-') || is_env_assignment(word) {
            value_pending = runner.is_some() && RUNNER_VALUE_FLAGS.contains(&word.as_str());
            if runner.is_some() && (word == "-c" || word == "--call") {
                let call = wrapper.args.get(idx + 1);
                call.into_iter().for_each(|script| expand_script(script, depth + 1, out));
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
            piped_from: wrapper.piped_from.clone(),
            file_names_from_stdin: wrapper.file_names_from_stdin
                || matches!(wrapper.name.as_str(), "xargs" | "parallel"),
        };
        if is_wrapper(&inner) {
            continue;
        }
        let inert = is_inert_text_command(&inner.name, &inner.args);
        expand_invocation(inner, depth, out);
        if inert || runner.is_some() {
            break;
        }
    }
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

fn is_wrapper(inv: &Invocation) -> bool {
    WRAPPERS.contains(&inv.name.as_str())
        || (inv.name == "anvil" && inv.args.iter().any(|a| a == "run"))
        || runner_args_start(inv).is_some()
}

fn is_interpreter(name: &str) -> bool {
    matches!(name, "py" | "node" | "deno" | "bun" | "perl" | "ruby" | "php")
        || name.starts_with("python")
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

fn printed_text(seg: &Segment) -> Option<String> {
    let (head, args) = strip_prelude(&seg.args).split_first()?;
    PRINTERS.contains(&command_name(head).as_str()).then(|| args.join(" "))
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

fn collect_inline_code(inv: &Invocation, depth: usize, out: &mut Expansion) {
    for (idx, arg) in inv.args.iter().enumerate() {
        let is_flag = matches!(
            arg.as_str(),
            "-c" | "-e" | "-E" | "-r" | "-p" | "-pe" | "-ne" | "--eval" | "--print" | "eval"
        );
        let Some(code) = inv.args.get(idx + 1).filter(|_| is_flag) else {
            continue;
        };
        if spawns_processes(code) {
            for literal in string_literals(code) {
                expand_script(&literal, depth + 1, out);
            }
        }
        out.inline_code.push(code.clone());
    }
    out.inline_code.extend(inv.stdin_text.iter().cloned());
}

fn spawns_processes(code: &str) -> bool {
    ["system(", "subprocess", "exec", "spawn", "popen", "Popen", "passthru("]
        .iter()
        .any(|marker| code.contains(marker))
}

/// Extracts the contents of quoted string literals from inline source code.
pub fn string_literals(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut quote: Option<char> = None;
    let mut cur = String::new();
    let mut escaped = false;
    for ch in code.chars() {
        let Some(open) = quote else {
            if matches!(ch, '"' | '\'' | '`') {
                quote = Some(ch);
            }
            continue;
        };
        if escaped {
            cur.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == open {
            quote = None;
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    out
}
