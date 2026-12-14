//! Destructive-operation rules over expanded shell invocations.

use std::path::Path;

use anvil_core::config::security_guard::GuardCategory;

use super::expand::{Invocation, is_inert_text_command, string_literals};
use super::targets::is_dangerous;
use super::worktree::holds_work;
use super::{Risk, cloud, command_name};

pub mod sql;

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
const CODE_DELETE_MARKERS: &[&str] =
    &["rmtree", "rmSync", "rmdirSync", "rm_rf", "rm_r(", "rimraf", "fs.rm(", "removeSync"];
/// Inline-code expressions that name the home directory without a path literal
/// (`require('os').homedir()`, `Path.home()`), so a deletion aimed at them is as dangerous as `~`.
const CODE_HOME_EXPRESSIONS: &[&str] = &[
    "homedir()",
    "Path.home()",
    "expanduser(",
    "process.env.HOME",
    "process.env.USERPROFILE",
    "os.environ['HOME']",
    "os.environ[\"HOME\"]",
    "getenv('HOME')",
    "getenv(\"HOME\")",
    "getenv('USERPROFILE')",
    "getenv(\"USERPROFILE\")",
    "Dir.home",
    "ENV['HOME']",
    "ENV[\"HOME\"]",
    "home_dir()",
];

/// A deletion command split into its recursive flag and operands.
struct Deletion {
    recursive: bool,
    targets: Vec<String>,
}

/// Describes why `inv` is destructive, or `None` when it is routine.
pub fn describe(root: &Path, inv: &Invocation) -> Option<Risk> {
    if inv.name.is_empty() {
        return None;
    }
    // Before the inert-text check: `sls` is both Serverless and the PowerShell `Select-String` alias.
    if let Some(risk) = cloud::describe(inv) {
        return Some(risk);
    }
    if is_inert_text_command(&inv.name, &inv.args) {
        return None;
    }
    let local = match inv.name.as_str() {
        "git" => describe_git(&inv.args).map(|d| Risk::new(GuardCategory::Git, d)),
        "find" => describe_find(root, &inv.args).map(|d| Risk::new(GuardCategory::Filesystem, d)),
        _ => describe_deletion(root, inv).map(|d| Risk::new(GuardCategory::Filesystem, d)),
    };
    local
        .or_else(|| describe_disk(inv).map(|d| Risk::new(GuardCategory::Disk, d)))
        .or_else(|| describe_database(root, inv).map(|d| Risk::new(GuardCategory::Database, d)))
}

/// Describes destructive filesystem calls inside inline interpreter source.
pub fn describe_code(root: &Path, code: &str) -> Option<Risk> {
    let deletes = CODE_DELETE_MARKERS.iter().any(|marker| code.contains(marker));
    let aims_at_home = CODE_HOME_EXPRESSIONS.iter().any(|expr| code.contains(expr));
    (deletes && (aims_at_home || string_literals(code).iter().any(|lit| is_dangerous(root, lit))))
        .then_some(Risk::new(GuardCategory::Filesystem, "recursive deletion from inline code"))
}

/// Describes destructive SQL, MongoDB, or Redis text sent to an MCP tool's SQL field; for a
/// database server (`database_tool`) also any write or schema change.
pub fn describe_query(text: &str, database_tool: bool) -> Option<Risk> {
    let write = || match sql::query_access(text) {
        sql::access::Access::Write(what) if database_tool => Some(what),
        _ => None,
    };
    sql::describe_text(text, true).or_else(write).map(|d| Risk::new(GuardCategory::Database, d))
}

/// Returns `true` when a git invocation disables hooks (`--no-verify`, `commit -n`, `core.hooksPath`).
pub fn bypasses_git_hooks(inv: &Invocation) -> bool {
    if inv.name != "git" {
        return false;
    }
    if inv
        .args
        .windows(2)
        .any(|w| w[0] == "-c" && w[1].to_ascii_lowercase().starts_with("core.hookspath="))
    {
        return true;
    }
    let Some((sub, rest)) = split_git_subcommand(&inv.args) else {
        return false;
    };
    let mut skip_value = false;
    for arg in rest {
        if std::mem::take(&mut skip_value) {
            continue;
        }
        if arg == "--" {
            return false;
        }
        if arg == "--no-verify" || (sub == "commit" && is_commit_skip_cluster(arg)) {
            return true;
        }
        skip_value = matches!(arg.as_str(), "--message" | "--file" | "--author" | "--date")
            || (is_short_cluster(arg) && arg.ends_with(['m', 'F', 'C', 'c', 't']));
    }
    false
}

/// Splits a git argument list into its subcommand and the arguments after it.
pub fn split_git_subcommand(args: &[String]) -> Option<(&str, &[String])> {
    let mut idx = 0usize;
    while let Some(arg) = args.get(idx) {
        if matches!(arg.as_str(), "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace") {
            idx += 2;
        } else if arg.starts_with('-') {
            idx += 1;
        } else {
            return Some((arg.as_str(), &args[idx + 1..]));
        }
    }
    None
}

fn is_commit_skip_cluster(arg: &str) -> bool {
    let value_flag = arg.find(['m', 'F', 'C', 'c', 't']).unwrap_or(arg.len());
    is_short_cluster(arg) && arg[..value_flag].contains('n')
}

fn is_short_cluster(arg: &str) -> bool {
    arg.len() > 1 && arg.starts_with('-') && arg[1..].chars().all(|c| c.is_ascii_alphabetic())
}

fn describe_git(args: &[String]) -> Option<&'static str> {
    let (sub, rest) = split_git_subcommand(args)?;
    let has = |flag: &str| rest.iter().any(|a| a == flag);
    let whole_tree = rest.iter().any(|a| matches!(a.as_str(), "." | "./" | ":/" | "*" | ":"));
    match sub {
        "reset" if has("--hard") => Some("destructive git reset (`git reset --hard`)"),
        "checkout" if whole_tree || has_flag(rest, 'f', "--force") => {
            Some("discarding working tree changes (`git checkout`)")
        }
        "switch" if has("--discard-changes") || has_flag(rest, 'f', "--force") => {
            Some("discarding working tree changes (`git switch`)")
        }
        "restore" if whole_tree && restores_worktree(rest) => {
            Some("discarding all working tree changes (`git restore`)")
        }
        "clean" if has_flag(rest, 'f', "--force") && !has_flag(rest, 'n', "--dry-run") => {
            Some("force-deleting untracked files (`git clean -f`)")
        }
        "push" => describe_git_push(rest),
        "stash" if has("drop") || has("clear") => Some("deleting stashed work (`git stash`)"),
        "branch" if has_flag(rest, 'D', "-D") => Some("force-deleting a branch (`git branch -D`)"),
        "reflog" if has("expire") || has("delete") => Some("deleting git recovery history"),
        "filter-branch" | "filter-repo" => Some("rewriting repository history"),
        "update-ref" if has("-d") => Some("deleting a git ref"),
        _ => None,
    }
}

fn describe_git_push(rest: &[String]) -> Option<&'static str> {
    let forced = has_flag(rest, 'f', "--force")
        || rest.iter().any(|a| a == "--mirror" || a.starts_with('+') || a.starts_with("--force-"));
    if forced {
        return Some("force pushing (`git push --force`)");
    }
    let deletes =
        has_flag(rest, 'd', "--delete") || rest.iter().any(|a| a.len() > 1 && a.starts_with(':'));
    deletes.then_some("deleting a remote ref (`git push --delete`)")
}

fn restores_worktree(rest: &[String]) -> bool {
    !has_flag(rest, 'S', "--staged") || has_flag(rest, 'W', "--worktree")
}

/// Matches `--long` or a short flag inside a cluster such as `-fd`.
fn has_flag(args: &[String], short: char, long: &str) -> bool {
    args.iter().any(|a| a == long || (is_short_cluster(a) && a.contains(short)))
}

fn describe_deletion(root: &Path, inv: &Invocation) -> Option<&'static str> {
    if inv.name.contains("io.directory]::delete") {
        return Some("recursive directory deletion through .NET");
    }
    if inv.args.iter().any(|a| a == "--no-preserve-root") {
        return Some("recursive deletion near filesystem root (`rm -rf /`)");
    }
    let del = parse_deletion(inv)?;
    if !del.recursive {
        return None;
    }
    let placeholder_only = del.targets.iter().all(|t| t.contains("{}"));
    if inv.fed_by_pipe && (del.targets.is_empty() || placeholder_only) {
        return Some("bulk recursive deletion of piped paths");
    }
    if del.targets.iter().any(|t| is_dangerous(root, t)) {
        return Some(
            "recursive deletion of the root, home, working tree, `.git`, or a path outside the repository",
        );
    }
    del.targets.iter().any(|t| holds_work(root, t)).then_some(
        "recursive deletion of files git tracks or has not saved yet (only ignored build output is routine)",
    )
}

fn parse_deletion(inv: &Invocation) -> Option<Deletion> {
    let is_windows_delete = matches!(inv.name.as_str(), "rd" | "rmdir" | "del" | "erase");
    if !is_windows_delete && !matches!(inv.name.as_str(), "rm" | "remove-item" | "ri" | "rimraf") {
        return None;
    }
    let mut del = Deletion { recursive: inv.name == "rimraf", targets: Vec::new() };
    let mut flags_done = false;
    for arg in &inv.args {
        let lower = arg.to_ascii_lowercase();
        if flags_done {
            del.targets.extend(expand_braces(arg));
        } else if lower == "--" {
            flags_done = true;
        } else if lower.starts_with('-') && lower.len() > 1 {
            del.recursive |= is_recursive_flag(&lower);
        } else if is_windows_delete && lower.len() == 2 && lower.starts_with('/') {
            del.recursive |= lower == "/s";
        } else if lower.contains('{') {
            del.targets.extend(expand_braces(arg));
        } else {
            let items = arg.split(',').map(str::trim).filter(|t| !t.is_empty());
            del.targets.extend(items.map(str::to_owned));
        }
    }
    Some(del)
}

/// Expands POSIX brace lists (`{src,.git}`, `a{1,2}b`) the way the shell would before `rm` runs.
/// Words without a comma-separated list, such as `${HOME}` or the `xargs` placeholder `{}`, stay
/// as written.
fn expand_braces(word: &str) -> Vec<String> {
    let bytes = word.as_bytes();
    let mut depth = 0usize;
    let mut open = None;
    let mut commas = Vec::new();
    for (idx, &b) in bytes.iter().enumerate() {
        match b {
            b'{' if !(idx > 0 && bytes[idx - 1] == b'$') => {
                if depth == 0 {
                    open = Some(idx);
                    commas.clear();
                }
                depth += 1;
            }
            b',' if depth == 1 => commas.push(idx),
            b'}' if depth > 0 => {
                depth -= 1;
                if depth > 0 {
                    continue;
                }
                let Some(start) = open.take() else { continue };
                if commas.is_empty() {
                    continue;
                }
                let (prefix, suffix) = (&word[..start], &word[idx + 1..]);
                let mut bounds = vec![start];
                bounds.extend(&commas);
                bounds.push(idx);
                return bounds
                    .windows(2)
                    .flat_map(|w| {
                        expand_braces(&format!("{prefix}{}{suffix}", &word[w[0] + 1..w[1]]))
                    })
                    .collect();
            }
            _ => {}
        }
    }
    vec![word.to_owned()]
}

fn is_recursive_flag(lower: &str) -> bool {
    if lower == "--recursive" || lower.starts_with("-rec") {
        return true;
    }
    !lower.starts_with("--")
        && lower.contains('r')
        && lower[1..].chars().all(|c| matches!(c, 'r' | 'f' | 'i' | 'v' | 'd'))
}

fn describe_find(root: &Path, args: &[String]) -> Option<&'static str> {
    let runs_rm = args.windows(2).any(|w| {
        matches!(w[0].as_str(), "-exec" | "-execdir" | "-ok") && command_name(&w[1]) == "rm"
    });
    if !runs_rm && !args.iter().any(|a| a == "-delete") {
        return None;
    }
    let filtered = args.windows(2).any(|w| {
        FIND_FILTERS.contains(&w[0].as_str()) && !matches!(w[1].as_str(), "*" | "*.*" | "**")
    });
    let outside = args
        .iter()
        .take_while(|a| !a.starts_with('-') && !matches!(a.as_str(), "!" | "("))
        .any(|start| !matches!(start.as_str(), "." | "./") && is_dangerous(root, start));
    (!filtered || outside).then_some("bulk deletion through `find`")
}

fn describe_disk(inv: &Invocation) -> Option<&'static str> {
    let name = inv.name.as_str();
    let raw_device_write = name == "dd" && inv.args.iter().any(|a| a.starts_with("of=/dev/"));
    let formats = name.starts_with("mkfs")
        || matches!(name, "diskpart" | "format-volume" | "clear-disk" | "wipefs");
    (raw_device_write || formats).then_some("formatting or overwriting a disk device")
}

fn describe_database(root: &Path, inv: &Invocation) -> Option<&'static str> {
    let has = |word: &str| inv.args.iter().any(|a| a.eq_ignore_ascii_case(word));
    if has("migrate:fresh") || has("db:wipe") {
        return Some("destructive database wipe (`migrate:fresh` / `db:wipe`)");
    }
    if (inv.name == "prisma" || has("prisma")) && has("migrate") && has("reset") {
        return Some("destructive database reset (`prisma migrate reset`)");
    }
    sql::describe_invocation(inv).or_else(|| sql::describe_client_write(root, inv))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::expand::expand;

    fn category(cmd: &str) -> Option<GuardCategory> {
        let root = Path::new("/home/ada/repo");
        expand(cmd).invocations.iter().find_map(|inv| describe(root, inv)).map(|r| r.category)
    }

    #[test]
    fn force_push_variants_are_git_risks() {
        for cmd in [
            "git push --force",
            "git push -f origin main",
            "git push --force-with-lease",
            "git push --force-with-lease=main:abc origin main",
            "git push --force-if-includes origin main",
            "git push origin main --force-with-lease",
        ] {
            assert_eq!(category(cmd), Some(GuardCategory::Git), "{cmd}");
        }
        for cmd in ["git push", "git push -u origin main", "git push --follow-tags"] {
            assert_eq!(category(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn database_clients_flag_loose_statements_and_nosql_calls() {
        for cmd in [
            "psql -c \"TRUNCATE users\"",
            "psql -c \"DELETE FROM users\"",
            "psql -c \"DROP INDEX idx_users\"",
            "mysql -e \"ALTER TABLE users DROP COLUMN email\"",
            "mongosh --eval \"db.dropDatabase()\"",
            "mongo app --eval \"db.users.drop()\"",
            "redis-cli FLUSHALL",
            "redis-cli -h cache flushdb",
            "echo 'TRUNCATE users' | psql",
            "psql <<EOF\nDELETE FROM users;\nEOF",
            "docker exec db psql -c \"TRUNCATE users\"",
            "sudo redis-cli flushall",
        ] {
            assert_eq!(category(cmd), Some(GuardCategory::Database), "{cmd}");
        }
    }

    #[test]
    fn database_clients_pass_read_only_statements_and_any_write_asks() {
        assert_eq!(
            category("psql -c \"DELETE FROM users WHERE id = 1\""),
            Some(GuardCategory::Database),
            "a filtered write still changes data"
        );
        for cmd in [
            "psql -c \"SELECT * FROM users\"",
            "redis-cli GET key",
            "mongosh --eval \"db.users.find()\"",
            "truncate -s 0 app.log",
            "cargo test truncate users",
        ] {
            assert_eq!(category(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn categories_follow_the_kind_of_risk() {
        assert_eq!(category("rm -rf /"), Some(GuardCategory::Filesystem));
        assert_eq!(category("find . -delete"), Some(GuardCategory::Filesystem));
        assert_eq!(category("mkfs.ext4 /dev/sda1"), Some(GuardCategory::Disk));
        assert_eq!(category("git reset --hard"), Some(GuardCategory::Git));
        assert_eq!(category("psql -c \"DROP TABLE users\""), Some(GuardCategory::Database));
        assert_eq!(category("sudo aws ec2 terminate-instances"), Some(GuardCategory::Cloud));
        assert_eq!(category("terraform destroy"), Some(GuardCategory::Infra));
        assert_eq!(category("docker system prune"), Some(GuardCategory::Containers));
    }

    #[test]
    fn shell_expansions_do_not_hide_deletion_targets() {
        for cmd in [
            "rm -rf {src,.git}",
            "rm -rf {~,x}",
            "rm -rf a{,/../..}",
            "rm -rf \"$PWD\"",
            "rm -rf \"$(pwd)\"",
            "find . -name '*' -delete",
            "ls | xargs -I{} rm -rf {}",
        ] {
            assert_eq!(category(cmd), Some(GuardCategory::Filesystem), "{cmd}");
        }
        for cmd in ["rm -rf \"$(pwd)/build\"", "find . -name '*.pyc' -delete", "rm -rf ${TMPDIR}x"]
        {
            assert_eq!(category(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn brace_lists_expand_like_the_shell() {
        assert_eq!(expand_braces("{a,b}"), vec!["a", "b"]);
        assert_eq!(expand_braces("x{1,2}y"), vec!["x1y", "x2y"]);
        assert_eq!(expand_braces("{a,{b,c}}"), vec!["a", "b", "c"]);
        assert_eq!(expand_braces("${HOME}"), vec!["${HOME}"]);
        assert_eq!(expand_braces("{}"), vec!["{}"]);
    }
}
