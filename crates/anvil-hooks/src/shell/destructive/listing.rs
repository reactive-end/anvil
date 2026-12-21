//! What a listing command (`find`, `ls`, `Get-ChildItem`, `git ls-files`) names: where it starts,
//! and whether a filter narrows it. A deletion fed by it reaches exactly that.

use super::super::git::split_git_subcommand;

/// `find` tests that pick files by name, age, or size. `-type` does not narrow enough to count.
const FIND_FILTERS: &[&str] = &[
    "-name",
    "-iname",
    "-path",
    "-ipath",
    "-wholename",
    "-regex",
    "-iregex",
    "-empty",
    "-mtime",
    "-mmin",
    "-atime",
    "-ctime",
    "-newer",
    "-size",
    "-user",
];
/// `fd` options that take a value, and those that filter with it.
const FD_VALUE_OPTIONS: &[&str] =
    &["-d", "--max-depth", "-t", "--type", "-E", "--exclude", "-j", "--threads", "--min-depth"];
const FD_FILTERS: &[&str] =
    &["-e", "--extension", "-g", "--glob", "-S", "--size", "--changed-before"];

/// The files a listing command names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// Folders (or patterns) it lists.
    pub starts: Vec<String>,
    /// Whether it names only part of what is there.
    pub filtered: bool,
}

impl Listing {
    /// The listing `name args` prints, or `None` when the program is not a lister known here.
    pub fn of(name: &str, args: &[String]) -> Option<Self> {
        let mut listing = match name {
            "find" => find(args),
            "fd" | "fdfind" => fd(args),
            "ls" | "dir" | "echo" | "printf" => names(args),
            "get-childitem" | "gci" => childitem(args),
            "git" => git(args)?,
            _ => return None,
        };
        if listing.starts.is_empty() {
            listing.starts.push(".".to_owned());
        }
        Some(listing)
    }
}

fn find(args: &[String]) -> Listing {
    let starts = args
        .iter()
        .skip_while(|a| matches!(a.as_str(), "-H" | "-L" | "-P"))
        .take_while(|a| !a.starts_with('-') && !matches!(a.as_str(), "!" | "("))
        .cloned()
        .collect();
    let filtered = args.windows(2).any(|w| {
        FIND_FILTERS.contains(&w[0].as_str()) && !matches!(w[1].as_str(), "*" | "*.*" | "**")
    });
    Listing { starts, filtered }
}

fn fd(args: &[String]) -> Listing {
    let mut filtered = false;
    let mut operands: Vec<String> = Vec::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "-x" | "-X" | "--exec" | "--exec-batch" => break,
            option if FD_FILTERS.contains(&option) => {
                filtered = true;
                words.next();
            }
            option if FD_VALUE_OPTIONS.contains(&option) => {
                words.next();
            }
            option if option.starts_with('-') => {}
            operand => operands.push(operand.to_owned()),
        }
    }
    if operands.is_empty() {
        return Listing { starts: operands, filtered };
    }
    let pattern = operands.remove(0);
    Listing { starts: operands, filtered: filtered || !matches!(pattern.as_str(), "." | "") }
}

/// `ls <paths>`: a pattern such as `*.log` picks files, a bare `*` does not.
fn names(args: &[String]) -> Listing {
    let operands: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let filtered = !operands.is_empty() && operands.iter().all(|a| picks_files(a));
    Listing { starts: operands.into_iter().map(|a| folder_of(a)).collect(), filtered }
}

/// The last segment holds a wildcard and something else besides it.
fn picks_files(path: &str) -> bool {
    let last = path.rsplit(['/', '\\']).next().unwrap_or(path);
    last.contains(['*', '?']) && last.chars().any(|c| c.is_ascii_alphanumeric())
}

/// The folder a pattern looks in; a path without one is the folder itself.
fn folder_of(path: &str) -> String {
    if !path.contains(['*', '?']) {
        return path.to_owned();
    }
    match path.rsplit_once(['/', '\\']) {
        Some(("", _)) => "/".to_owned(),
        Some((folder, _)) => folder.to_owned(),
        None => ".".to_owned(),
    }
}

fn childitem(args: &[String]) -> Listing {
    let mut filtered = false;
    let mut starts = Vec::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.to_ascii_lowercase().as_str() {
            "-filter" | "-include" => {
                filtered |= words.next().is_some_and(|v| !matches!(v.as_str(), "*" | "*.*"));
            }
            "-exclude" | "-depth" | "-attributes" => {
                words.next();
            }
            "-path" | "-literalpath" => starts.extend(words.next().cloned()),
            option if option.starts_with('-') => {}
            _ => starts.push(word.clone()),
        }
    }
    filtered |= !starts.is_empty() && starts.iter().all(|s| picks_files(s));
    Listing { starts: starts.iter().map(|s| folder_of(s)).collect(), filtered }
}

/// `git ls-files`, narrowed by a pathspec or by listing ignored files only.
fn git(args: &[String]) -> Option<Listing> {
    let (sub, rest) = split_git_subcommand(args)?;
    if sub != "ls-files" {
        return None;
    }
    let pathspecs: Vec<String> = rest.iter().filter(|a| !a.starts_with('-')).cloned().collect();
    let ignored =
        rest.iter().any(|a| matches!(a.as_str(), "-i" | "--ignored" | "-d" | "--deleted"));
    let filtered = ignored || (!pathspecs.is_empty() && pathspecs.iter().all(|p| picks_files(p)));
    Some(Listing { starts: pathspecs.iter().map(|p| folder_of(p)).collect(), filtered })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(cmd: &str) -> (Vec<String>, bool) {
        let mut words = cmd.split(' ').map(str::to_owned);
        let name = words.next().expect("program");
        let args: Vec<String> = words.collect();
        let found = Listing::of(&name, &args).expect(cmd);
        (found.starts, found.filtered)
    }

    #[test]
    fn listings_say_where_they_start_and_whether_they_are_filtered() {
        for (cmd, start, filtered) in [
            ("find", ".", false),
            ("find ~ -type f", "~", false),
            ("find build -name *.o", "build", true),
            ("find . -name *", ".", false),
            ("ls", ".", false),
            ("ls -a ~", "~", false),
            ("ls *.log", ".", true),
            ("ls build/*", "build", false),
            ("ls /*", "/", false),
            ("get-childitem ~ -Recurse", "~", false),
            ("gci -Path src -Recurse -Filter *.tmp", "src", true),
            ("git ls-files", ".", false),
            ("git ls-files docs/*.md", "docs", true),
            ("git -C . ls-files -i", ".", true),
            ("fd . src -x rm", "src", false),
            ("fd -e log", ".", true),
            ("fd old build", "build", true),
        ] {
            assert_eq!(listing(cmd), (vec![start.to_owned()], filtered), "{cmd}");
        }
        assert_eq!(Listing::of("cat", &["list.txt".to_owned()]), None);
        assert_eq!(Listing::of("git", &["log".to_owned()]), None);
    }
}
