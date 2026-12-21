//! Source given to a language interpreter on the command line, and the commands it starts.

use super::super::command_name;
use super::Invocation;

/// Options after which the next word is source.
const CODE_FLAGS: &[&str] =
    &["-c", "-e", "-E", "-r", "-p", "-pe", "-ne", "--eval", "--print", "-eval", "eval"];
const AWKS: &[&str] = &["awk", "gawk", "mawk", "nawk"];
/// Languages where backticks run a command.
const BACKTICK_RUNS: &[&str] = &["ruby", "perl", "php", "julia"];
/// Names of the calls that start another program, as they begin in source.
const SPAWN_MARKERS: &[&str] = &[
    "system",
    "subprocess",
    "exec",
    "spawn",
    "popen",
    "Popen",
    "passthru",
    "do shell script",
    "run(",
    "Command.new",
    "ProcessBuilder",
];
/// Words of a list literal read as one command line; longer lists are data.
const MAX_LIST_WORDS: usize = 24;

/// A command inline source starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spawned {
    /// Text a shell runs: `os.system("rm -rf ~")`.
    Line(String),
    /// A program and its arguments: `subprocess.run(["rm", "-rf", "/"])`.
    Program(Vec<String>),
}

pub fn is_interpreter(name: &str) -> bool {
    matches!(
        name,
        "py" | "node"
            | "nodejs"
            | "deno"
            | "bun"
            | "perl"
            | "ruby"
            | "php"
            | "osascript"
            | "rscript"
            | "julia"
            | "groovy"
            | "elixir"
            | "erl"
            | "tclsh"
    ) || ["python", "pypy", "lua"].iter().any(|prefix| name.starts_with(prefix))
}

/// The source `inv` hands to its interpreter: after `-c`/`-e`, through stdin, or as awk's program.
pub fn interpreter_code(inv: &Invocation) -> Vec<String> {
    if AWKS.contains(&inv.name.as_str()) {
        return inv.args.iter().filter(|arg| arg.contains("system(")).cloned().collect();
    }
    if !is_interpreter(&inv.name) {
        return Vec::new();
    }
    let mut code: Vec<String> = inv
        .args
        .windows(2)
        .filter(|w| CODE_FLAGS.contains(&w[0].as_str()))
        .map(|w| w[1].clone())
        .collect();
    code.extend(inv.stdin_text.iter().cloned());
    code
}

/// The commands `source` starts, read from the literals of its spawning calls whether they are one
/// line of text or the words of a list.
pub fn spawned_commands(interpreter: &str, source: &str) -> Vec<Spawned> {
    let mut found = Vec::new();
    if BACKTICK_RUNS.contains(&interpreter) {
        found.extend(delimited(source).into_iter().map(Spawned::Line));
    }
    for literals in spawning_calls(source) {
        let words = &literals[..literals.len().min(MAX_LIST_WORDS)];
        // Every suffix is tried as a program: `["sudo", "rm", ...]`, or an earlier literal, can
        // come before the one that matters.
        found.extend(
            words
                .iter()
                .enumerate()
                .filter(|(_, word)| names_program(word))
                .map(|(at, _)| Spawned::Program(words[at..].to_vec())),
        );
        found.extend(literals.iter().map(|text| Spawned::Line(text.clone())));
        // `execSync("rm -rf " + "/")`: a literal that stops mid-line goes on in the next ones.
        let unfinished = words.iter().enumerate().filter(|(_, w)| w.ends_with(char::is_whitespace));
        found.extend(unfinished.map(|(at, _)| Spawned::Line(words[at..].join(" "))));
    }
    found
}

/// Whether `source` calls something that starts another program.
pub fn starts_programs(source: &str) -> bool {
    !spawning_calls(source).is_empty()
}

/// The string literals each spawning call receives. A call given only variables gets every literal
/// of the source, since any of them may be the command.
fn spawning_calls(source: &str) -> Vec<Vec<String>> {
    let scan = Scan::of(source);
    let mut calls = Vec::new();
    for marker in SPAWN_MARKERS {
        for at in scan.positions(marker) {
            let Some((start, end)) = scan.arguments(at + marker.trim_end_matches('(').len()) else {
                continue;
            };
            let given: Vec<String> = scan.literals_between(start, end);
            let all = || scan.literals.iter().map(|l| l.text.clone()).collect();
            let literals = if given.is_empty() { all() } else { given };
            if !literals.is_empty() && !calls.contains(&literals) {
                calls.push(literals);
            }
        }
    }
    calls
}

/// Source with its string literals and `# ` comments blanked, so words inside them are not code.
struct Scan {
    code: Vec<char>,
    literals: Vec<Literal>,
}

struct Literal {
    start: usize,
    text: String,
}

impl Scan {
    fn of(source: &str) -> Self {
        let chars: Vec<char> = source.chars().collect();
        let mut scan = Self { code: chars.clone(), literals: Vec::new() };
        let mut at = 0usize;
        while at < chars.len() {
            let ch = chars[at];
            let end = if matches!(ch, '"' | '\'' | '`') {
                scan.read_literal(&chars, at)
            } else if ch == '#' && chars.get(at + 1) == Some(&' ') {
                chars[at..].iter().position(|c| *c == '\n').map_or(chars.len(), |len| at + len)
            } else {
                at += 1;
                continue;
            };
            scan.code[at..end].fill(' ');
            at = end;
        }
        scan
    }

    /// Reads the literal that opens at `start`, triple-quoted ones included, and returns its end.
    fn read_literal(&mut self, chars: &[char], start: usize) -> usize {
        let quote = chars[start];
        let triple = quote != '`' && chars[start..].starts_with(&[quote; 3]);
        let width = if triple { 3 } else { 1 };
        let mut text = String::new();
        let mut at = start + width;
        while at < chars.len() {
            if chars[at] == '\\' && at + 1 < chars.len() {
                text.push(chars[at + 1]);
                at += 2;
            } else if chars[at..].starts_with(&[quote; 3][..width]) {
                break;
            } else {
                text.push(chars[at]);
                at += 1;
            }
        }
        if at < chars.len() {
            self.literals.push(Literal { start, text });
        }
        (at + width).min(chars.len())
    }

    /// Where `marker` begins in the code; the start of a longer name does not count twice.
    fn positions(&self, marker: &str) -> Vec<usize> {
        let wanted: Vec<char> = marker.chars().collect();
        (0..self.code.len()).filter(|at| self.code[*at..].starts_with(&wanted)).collect()
    }

    /// The span of the arguments of a call whose name goes on from `from`: inside its parentheses,
    /// or up to the end of the statement for `system "rm -rf x"`. `None` when nothing is passed.
    fn arguments(&self, from: usize) -> Option<(usize, usize)> {
        let name_end = self.code[from.min(self.code.len())..]
            .iter()
            .position(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':')))
            .map(|len| from + len)?;
        let (start, end) = if self.code[name_end] == '(' {
            (name_end + 1, self.closing(name_end))
        } else {
            let statement = self.code[name_end..].iter().position(|c| matches!(c, ';' | '\n'));
            let end = statement.map_or(self.code.len(), |len| name_end + len);
            let first = self.literals.iter().find(|l| l.start >= name_end)?.start;
            let direct = self.code[name_end..first.min(end)].iter().all(|c| c.is_whitespace());
            if first >= end || !direct {
                return None;
            }
            (name_end, end)
        };
        let passes_code = self.code[start..end].iter().any(|c| !c.is_whitespace());
        (passes_code || !self.literals_between(start, end).is_empty()).then_some((start, end))
    }

    fn closing(&self, open: usize) -> usize {
        let mut depth = 0usize;
        for (at, ch) in self.code.iter().enumerate().skip(open) {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return at;
                    }
                }
                _ => {}
            }
        }
        self.code.len()
    }

    fn literals_between(&self, start: usize, end: usize) -> Vec<String> {
        let inside = self.literals.iter().filter(|l| (start..end).contains(&l.start));
        inside.map(|l| l.text.clone()).collect()
    }
}

fn names_program(word: &str) -> bool {
    let name = command_name(word);
    !word.starts_with('-')
        && !name.is_empty()
        && !word.contains(char::is_whitespace)
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// The commands of `` `...` ``, `%x(...)`, and `qx{...}`.
fn delimited(source: &str) -> Vec<String> {
    let mut found: Vec<String> = source.split('`').skip(1).step_by(2).map(str::to_owned).collect();
    for opener in ["%x", "qx"] {
        for (at, _) in source.match_indices(opener) {
            let mut rest = source[at + opener.len()..].chars();
            let close = match rest.next() {
                Some('(') => ')',
                Some('{') => '}',
                Some('[') => ']',
                Some(c @ ('/' | '|' | '!')) => c,
                _ => continue,
            };
            found.push(rest.take_while(|c| *c != close).collect());
        }
    }
    found
}

/// Extracts the contents of quoted string literals from inline source code.
pub fn string_literals(code: &str) -> Vec<String> {
    Scan::of(code).literals.into_iter().map(|literal| literal.text).collect()
}

#[cfg(test)]
mod tests {
    use crate::shell::expand::expand;

    /// Whether expanding `cmd` reaches `rm` with `target` among its arguments.
    fn removes(cmd: &str, target: &str) -> bool {
        expand(cmd)
            .invocations
            .iter()
            .any(|inv| inv.name == "rm" && inv.args.iter().any(|a| a == target))
    }

    #[test]
    fn commands_started_from_inline_source_are_found() {
        for cmd in [
            r#"python3 -c "import subprocess; subprocess.run(['rm', '-rf', '/x'])""#,
            r#"python3 -c "import os; os.system('rm -rf /x')""#,
            r#"python -c "import subprocess as s; s.run(['sudo', 'rm', '-rf', '/x'])""#,
            r#"node -e "require('child_process').execFileSync('rm', ['-rf', '/x'])""#,
            r#"node -e "require('child_process').execSync('rm -rf ' + '/x')""#,
            r#"awk 'BEGIN { system("rm -rf /x") }'"#,
            r#"lua -e 'os.execute("rm -rf /x")'"#,
            r"ruby -e '`rm -rf /x`'",
            r"ruby -e '%x(rm -rf /x)'",
            r#"osascript -e 'do shell script "rm -rf /x"'"#,
            r#"perl -e 'system "rm -rf /x"'"#,
            r#"python3 -c "import os; cmd = 'rm -rf /x'; os.system(cmd)""#,
            "python3 - <<'EOF'\nimport subprocess\nsubprocess.run(['rm', '-rf', '/x'])\nEOF",
        ] {
            assert!(removes(cmd, "/x"), "{cmd}");
        }
    }

    #[test]
    fn source_that_starts_nothing_is_only_text() {
        for cmd in [
            r#"python3 -c "print('rm', '-rf', '/x')""#,
            r"awk '{ print $1 }' rm",
            r#"node -e "console.log('rm -rf /x')""#,
            r#"python3 -c "import platform; platform.system(); print('rm -rf /x')""#,
            "python3 - <<'EOF'\ntext = \"\"\"it's: os.system('rm -rf /x')\"\"\"\nopen('a', 'w').write(text)\nEOF",
            "python3 - <<'EOF'\n# don't system('rm -rf /x')\nprint(1)\nEOF",
        ] {
            assert!(!removes(cmd, "/x"), "{cmd}");
        }
    }
}
