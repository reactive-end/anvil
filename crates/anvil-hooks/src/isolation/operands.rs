//! Which words of a shell command are paths: a searcher's pattern, the script of `sed`, `awk`, and
//! `jq`, the values of their options, and DOS switches (`/s`) are not, although many start with `/`.

use crate::shell::expand::Invocation;

/// Programs whose first operand is a pattern or a script, unless an option gives it.
const PATTERN_FIRST: &[&str] = &[
    "grep",
    "rg",
    "egrep",
    "fgrep",
    "ag",
    "ack",
    "tgrep",
    "findstr",
    "select-string",
    "sls",
    "sed",
    "awk",
    "jq",
];
/// Programs that take `/x` switches.
const DOS_SWITCHES: &[&str] =
    &["findstr", "dir", "tree", "xcopy", "robocopy", "copy", "move", "more", "type"];
/// Longest bare DOS switch (`/XD`, `/MIR`); a longer word after `/` is a folder.
const MAX_DOS_SWITCH: usize = 4;

/// Options that make a program work in another folder, or on a project file there.
const FOLDER_OPTIONS: &[(&str, &[&str])] = &[
    ("git", &["-C", "--git-dir", "--work-tree"]),
    ("npm", &["--prefix", "-C"]),
    ("pnpm", &["-C", "--dir", "--prefix"]),
    ("yarn", &["--cwd"]),
    ("bun", &["--cwd"]),
    ("cargo", &["--manifest-path", "-C", "--target-dir"]),
    ("go", &["-C"]),
    ("make", &["-C", "--directory", "-f", "--file"]),
    ("cmake", &["-S", "-B", "--build"]),
    ("mvn", &["-f", "--file"]),
    ("gradle", &["-p", "--project-dir"]),
    ("gradlew", &["-p", "--project-dir"]),
    ("docker", &["--project-directory", "-f", "--file"]),
    ("docker-compose", &["--project-directory", "-f", "--file"]),
    ("terraform", &["-chdir"]),
    ("tofu", &["-chdir"]),
    ("poetry", &["-C", "--directory", "--project"]),
    ("uv", &["--directory", "--project"]),
    ("composer", &["-d", "--working-dir"]),
    ("flutter", &["-C", "--directory"]),
    ("dart", &["-C", "--directory"]),
    ("dotnet", &["--project"]),
    ("ruff", &["--config"]),
    ("tsc", &["-p", "--project"]),
    ("anvil", &["--root"]),
];

/// The folders and project files `args` tell the program `name` to work on instead of the current
/// directory: `-C <dir>`, `--prefix=<dir>`.
pub fn working_folders(name: &str, args: &[String]) -> Vec<String> {
    let Some((_, options)) = FOLDER_OPTIONS.iter().find(|(program, _)| *program == name) else {
        return Vec::new();
    };
    let mut folders = Vec::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if options.contains(&word.as_str()) {
            folders.extend(words.next().cloned());
        } else if let Some((option, value)) = word.split_once('=')
            && options.contains(&option)
        {
            folders.push(value.to_owned());
        }
    }
    folders
}

/// What an option says about the words after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Takes {
    Nothing,
    /// The pattern or script itself, here or in the next word.
    Pattern {
        next: bool,
    },
    /// A file holding the pattern or script: a path like any operand.
    PatternFile,
    /// This many words that are not paths.
    Values(usize),
}

/// `true` when `name` is a searcher or takes a script, so its first operand is not a path.
pub fn takes_pattern(name: &str) -> bool {
    PATTERN_FIRST.contains(&name)
}

/// The non-option arguments of `inv`, without patterns, scripts, option values, and DOS switches.
pub fn operands(name: &str, inv: &Invocation) -> Vec<String> {
    let mut words = Vec::new();
    let mut pattern_given = !takes_pattern(name);
    let mut args = inv.args.iter().filter(|arg| !arg.is_empty());
    while let Some(arg) = args.next() {
        if is_dos_switch(name, arg) {
            pattern_given |= name == "findstr" && is_findstr_pattern(arg);
            continue;
        }
        if !arg.starts_with('-') {
            words.push(arg.clone());
            continue;
        }
        let skipped = match option(name, arg) {
            Takes::Nothing => 0,
            Takes::Values(count) => count,
            Takes::PatternFile => {
                pattern_given = true;
                0
            }
            Takes::Pattern { next } => {
                pattern_given = true;
                usize::from(next)
            }
        };
        for _ in 0..skipped {
            args.next();
        }
    }
    if !pattern_given && !words.is_empty() {
        words.remove(0);
    }
    words
}

fn option(name: &str, arg: &str) -> Takes {
    if !takes_pattern(name) {
        return Takes::Nothing;
    }
    if matches!(name, "select-string" | "sls") {
        let is_pattern = arg.eq_ignore_ascii_case("-pattern");
        return if is_pattern { Takes::Pattern { next: true } } else { Takes::Nothing };
    }
    if let Some(long) = arg.strip_prefix("--") {
        return long_option(long);
    }
    short_options(name, &arg[1..])
}

fn long_option(long: &str) -> Takes {
    let (key, next) = long.split_once('=').map_or((long, true), |(key, _)| (key, false));
    match key {
        "regexp" | "expression" => Takes::Pattern { next },
        "file" | "from-file" => Takes::PatternFile,
        // `rg --files <dir>` lists files: there is no pattern, and the first operand is a path.
        "files" => Takes::Pattern { next: false },
        "arg" | "argjson" => Takes::Values(2),
        "glob" | "iglob" | "type" | "type-not" | "max-count" | "max-depth" | "context"
        | "after-context" | "before-context" | "include" | "exclude" | "exclude-dir"
        | "replace" | "field-separator" | "assign" | "indent"
            if next =>
        {
            Takes::Values(1)
        }
        _ => Takes::Nothing,
    }
}

/// A cluster such as `-rne`: the first letter that takes a value takes the rest of the cluster, or
/// the next word.
fn short_options(name: &str, cluster: &str) -> Takes {
    let (pattern, file, value) = match name {
        // `-i` takes only a glued suffix (`-i.bak`).
        "sed" => ("e", "f", "il"),
        "awk" => ("e", "f", "Fv"),
        "jq" => ("", "f", ""),
        _ => ("e", "f", "ABCmgtd"),
    };
    let takes = |set: &str, c: char| set.contains(c);
    let found =
        cluster.char_indices().find(|(_, c)| [pattern, file, value].iter().any(|s| takes(s, *c)));
    let Some((at, letter)) = found else { return Takes::Nothing };
    let next = at + letter.len_utf8() == cluster.len();
    if takes(pattern, letter) {
        Takes::Pattern { next }
    } else if takes(file, letter) {
        Takes::PatternFile
    } else if next && !(name == "sed" && letter == 'i') {
        Takes::Values(1)
    } else {
        Takes::Nothing
    }
}

fn is_dos_switch(name: &str, arg: &str) -> bool {
    let Some(switch) = arg.strip_prefix('/').filter(|_| DOS_SWITCHES.contains(&name)) else {
        return false;
    };
    let word = switch.split(':').next().unwrap_or_default();
    (1..=MAX_DOS_SWITCH).contains(&word.len())
        && word.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '?' | '-'))
}

/// `/c:text` and `/g:file` give `findstr` what to look for.
fn is_findstr_pattern(switch: &str) -> bool {
    let switch = switch.to_ascii_lowercase();
    switch.starts_with("/c:") || switch.starts_with("/g:")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(line: &str) -> Vec<String> {
        let mut words = line.split(' ').map(|word| word.trim_matches('\'').to_owned());
        let name = words.next().expect("program");
        let inv = Invocation { name: name.clone(), args: words.collect(), ..Invocation::default() };
        operands(&name, &inv)
    }

    #[test]
    fn scripts_and_patterns_are_not_operands() {
        for line in [
            "sed -n /a/,/b/p notes",
            "sed -ne /a/p notes",
            "sed -n -e /a/p -e /b/p notes",
            "sed --expression=/a/p notes",
            "sed -i '' /a/d notes",
            "sed -i.before /a/d notes",
            "awk /a/ notes",
            "awk -F / -v x=/y /a/ notes",
            "jq .. notes",
            "jq --arg p /api .a notes",
            "grep /api notes",
            "grep -rne /api notes",
            "grep -A 3 -m 5 /api notes",
            "grep -rnA3 /api notes",
            "rg -g /src/** /api notes",
            "rg --glob /src/** /api notes",
            "select-string -Include *.ts -Pattern /api notes",
        ] {
            let found = paths(line);
            assert_eq!(found.last().map(String::as_str), Some("notes"), "{line}: {found:?}");
            assert!(!found.iter().any(|p| p.starts_with('/') || p == ".."), "{line}: {found:?}");
        }
    }

    #[test]
    fn dos_switches_are_not_operands_and_folders_are() {
        assert_eq!(paths("findstr /s /i login *.ts"), ["*.ts"]);
        assert_eq!(paths("findstr /s /c:login ../billing"), ["../billing"]);
        assert_eq!(paths("dir /s /b src"), ["src"]);
        assert_eq!(paths("robocopy src out /E /MIR /R:3"), ["src", "out"]);
        assert_eq!(paths("tree /home/someone"), ["/home/someone"]);
        assert_eq!(paths("ls /c"), ["/c"], "Git Bash's C: drive");
    }

    #[test]
    fn every_path_stays_when_an_option_gives_the_pattern() {
        assert_eq!(paths("sed -n -f ../x.sed notes"), ["../x.sed", "notes"]);
        assert_eq!(paths("grep -f ../words notes"), ["../words", "notes"]);
        assert_eq!(paths("grep -e login ../billing"), ["../billing"]);
        assert_eq!(paths("rg --files ../billing"), ["../billing"]);
        assert_eq!(paths("jq -e .a ../billing"), ["../billing"], "`-e` sets jq's exit status");
        assert_eq!(paths("cat -n ../billing"), ["../billing"]);
    }
}
