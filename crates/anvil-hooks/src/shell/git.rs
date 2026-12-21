//! `git` command lines: finding the subcommand past the global options, and the ones that discard
//! work, rewrite history, delete refs, or skip the repository's hooks.

use super::expand::Invocation;

/// Global options that take their value as the next word.
const VALUE_OPTIONS: &[&str] =
    &["-C", "-c", "--git-dir", "--work-tree", "--namespace", "--exec-path", "--config-env"];

/// Splits a git argument list into its subcommand and the arguments after it.
pub fn split_git_subcommand(args: &[String]) -> Option<(&str, &[String])> {
    let mut idx = 0usize;
    while let Some(arg) = args.get(idx) {
        if VALUE_OPTIONS.contains(&arg.as_str()) {
            idx += 2;
        } else if arg.starts_with('-') {
            idx += 1;
        } else {
            return Some((arg.as_str(), &args[idx + 1..]));
        }
    }
    None
}

/// Returns `true` when a git invocation disables hooks (`--no-verify`, `commit -n`, `core.hooksPath`).
pub fn bypasses_git_hooks(inv: &Invocation) -> bool {
    if inv.name != "git" {
        return false;
    }
    let sets_hooks_path = |word: &str| word.to_ascii_lowercase().starts_with("core.hookspath=");
    let overrides = inv.args.windows(2).any(|w| {
        matches!(w[0].as_str(), "-c" | "--config-env") && sets_hooks_path(&w[1])
            || sets_hooks_path(w[0].trim_start_matches("--config-env="))
    });
    if overrides {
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

/// Describes a git command that loses work or history, or `None` for a routine one.
pub fn describe(args: &[String]) -> Option<&'static str> {
    let (sub, rest) = split_git_subcommand(args)?;
    describe_discard(sub, rest).or_else(|| describe_lost_history(sub, rest))
}

/// Commands that throw away files of the working tree.
fn describe_discard(sub: &str, rest: &[String]) -> Option<&'static str> {
    let has = |flag: &str| rest.iter().any(|a| a == flag);
    let forced = has_flag(rest, 'f', "--force");
    let first = rest.first().map(String::as_str);
    match sub {
        "reset" if has("--hard") => Some("destructive git reset (`git reset --hard`)"),
        "checkout" if forced || discards_paths(rest) => {
            Some("discarding working tree changes (`git checkout`)")
        }
        "switch" if forced || has("--discard-changes") => {
            Some("discarding working tree changes (`git switch`)")
        }
        "restore" if restores_worktree(rest) && rest.iter().any(|a| is_folder_pathspec(a)) => {
            Some("discarding all working tree changes (`git restore`)")
        }
        "clean" if forced && !has_flag(rest, 'n', "--dry-run") => {
            Some("force-deleting untracked files (`git clean -f`)")
        }
        "worktree" if forced && first == Some("remove") => {
            Some("removing a worktree with unsaved changes (`git worktree remove --force`)")
        }
        "rm" if forced && has_flag(rest, 'r', "-r") && !has("--cached") => {
            Some("deleting tracked files with unsaved changes (`git rm -rf`)")
        }
        _ => None,
    }
}

/// Commands that drop commits, stashes, branches, or the means to recover them.
fn describe_lost_history(sub: &str, rest: &[String]) -> Option<&'static str> {
    let has = |flag: &str| rest.iter().any(|a| a == flag);
    match sub {
        "push" => describe_push(rest),
        "stash" if has("drop") || has("clear") => Some("deleting stashed work (`git stash`)"),
        "branch" if forces_branch_deletion(rest) => {
            Some("force-deleting a branch (`git branch -D`)")
        }
        "reflog" if has("expire") || has("delete") => Some("deleting git recovery history"),
        "gc" if has("--prune=now") || has("--prune=all") => {
            Some("deleting git recovery history (`git gc --prune=now`)")
        }
        "prune" if !has_flag(rest, 'n', "--dry-run") => Some("deleting unreachable git objects"),
        "filter-branch" | "filter-repo" => Some("rewriting repository history"),
        "update-ref" if has("-d") => Some("deleting a git ref"),
        _ => None,
    }
}

fn describe_push(rest: &[String]) -> Option<&'static str> {
    if has_flag(rest, 'n', "--dry-run") {
        return None;
    }
    let forced = has_flag(rest, 'f', "--force")
        || rest.iter().any(|a| a == "--mirror" || a.starts_with('+') || a.starts_with("--force-"));
    if forced {
        return Some("force pushing (`git push --force`)");
    }
    let deletes = has_flag(rest, 'd', "--delete")
        || rest.iter().any(|a| a == "--prune" || (a.len() > 1 && a.starts_with(':')));
    deletes.then_some("deleting a remote ref (`git push --delete`)")
}

/// `git checkout .`, or `git checkout [<ref>] -- <folder>`: a whole folder goes back to what is
/// committed. Naming single files stays routine.
fn discards_paths(rest: &[String]) -> bool {
    let after_dashes = rest.iter().position(|a| a == "--").map_or(&[][..], |at| &rest[at + 1..]);
    rest.iter().any(|a| is_whole_tree(a)) || after_dashes.iter().any(|a| is_folder_pathspec(a))
}

fn is_whole_tree(pathspec: &str) -> bool {
    matches!(pathspec, "." | "./" | ":/" | "*" | ":")
}

/// A pathspec that reaches more than the files it names: the whole tree, a glob, or a lowercase
/// word without an extension, which is a folder (`src`, `crates/core/`) and not a `Makefile`.
fn is_folder_pathspec(pathspec: &str) -> bool {
    if pathspec.starts_with('-') {
        return false;
    }
    let last = pathspec.trim_end_matches('/').rsplit('/').next().unwrap_or(pathspec);
    let names_folder = !last.contains('.') && !last.starts_with(|c: char| c.is_ascii_uppercase());
    is_whole_tree(pathspec) || pathspec.ends_with('/') || last.contains('*') || names_folder
}

fn restores_worktree(rest: &[String]) -> bool {
    !has_flag(rest, 'S', "--staged") || has_flag(rest, 'W', "--worktree")
}

fn forces_branch_deletion(rest: &[String]) -> bool {
    has_flag(rest, 'D', "-D") || (has_flag(rest, 'd', "--delete") && has_flag(rest, 'f', "--force"))
}

/// Matches `--long` or a short flag inside a cluster such as `-fd`.
fn has_flag(args: &[String], short: char, long: &str) -> bool {
    args.iter().any(|a| a == long || (is_short_cluster(a) && a.contains(short)))
}

fn is_commit_skip_cluster(arg: &str) -> bool {
    let value_flag = arg.find(['m', 'F', 'C', 'c', 't']).unwrap_or(arg.len());
    is_short_cluster(arg) && arg[..value_flag].contains('n')
}

fn is_short_cluster(arg: &str) -> bool {
    arg.len() > 1 && arg.starts_with('-') && arg[1..].chars().all(|c| c.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn described(cmd: &str) -> Option<&'static str> {
        let words: Vec<String> = cmd.split(' ').skip(1).map(str::to_owned).collect();
        describe(&words)
    }

    #[test]
    fn commands_that_lose_work_or_history_are_described() {
        for cmd in [
            "git push --force",
            "git push -f origin main",
            "git push --force-with-lease=main:abc origin main",
            "git push origin main --force-if-includes",
            "git push --prune origin",
            "git branch -D old",
            "git branch --delete --force old",
            "git branch -d -f old",
            "git worktree remove --force ../wt",
            "git gc --prune=now --aggressive",
            "git prune",
            "git restore src",
            "git restore crates/core/",
            "git checkout -- src",
            "git checkout HEAD~1 -- crates",
            "git rm -rf src",
            "git -C sub reset --hard",
            "git --git-dir x/.git --work-tree x reset --hard",
        ] {
            assert!(described(cmd).is_some(), "{cmd}");
        }
    }

    #[test]
    fn routine_commands_are_not_described() {
        for cmd in [
            "git push",
            "git push -u origin main",
            "git push --follow-tags",
            "git push --dry-run --force",
            "git branch -d merged",
            "git worktree remove ../wt",
            "git gc",
            "git restore src/main.rs",
            "git restore Makefile",
            "git restore --staged src",
            "git checkout -- src/main.rs",
            "git checkout -b feature",
            "git checkout main",
            "git rm -r --cached dist",
            "git rm old.rs",
        ] {
            assert_eq!(described(cmd), None, "{cmd}");
        }
    }
}
