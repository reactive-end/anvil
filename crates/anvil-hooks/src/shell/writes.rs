//! The paths a shell command visibly writes, resolved against the directories it `cd`s into.

use super::cmdlets::powershell_writes;
use super::dirs::{join, with_directories};
use super::expand::{Invocation, expand};
use super::git::split_git_subcommand;

/// Lists the paths `cmd` visibly writes: redirections and operands of file-writing commands.
///
/// Relative paths are relative to the session's working directory: a `cd`, `pushd`, or
/// `Set-Location` with a literal argument earlier in the command line is applied and `.`/`..` are
/// resolved. Operands that hold an unexpanded variable, or follow a `cd` to an unknown directory,
/// cannot be checked statically and are left out.
pub fn written_paths(cmd: &str) -> Vec<String> {
    let invocations = expand(cmd).invocations;
    let mut paths = Vec::new();
    for (inv, base) in with_directories(&invocations) {
        paths.extend(raw_writes(inv).iter().filter_map(|raw| join(base.as_deref(), raw)));
    }
    paths
}

/// Redirect targets that discard output instead of writing a file.
pub fn is_discard(out: &str) -> bool {
    matches!(
        out.to_ascii_lowercase().as_str(),
        "/dev/null" | "nul" | "$null" | "1" | "2" | "/dev/stderr" | "/dev/stdout"
    )
}

/// The paths `inv` writes, creates, moves, or deletes, as written: relative to the directory it
/// runs in, variables unexpanded.
pub fn raw_writes(inv: &Invocation) -> Vec<String> {
    let mut paths: Vec<String> =
        inv.outputs.iter().filter(|out| !is_discard(out)).cloned().collect();
    paths.extend(inv.args.iter().filter_map(|a| a.strip_prefix("--output=")).map(str::to_owned));
    let operands = || inv.args.iter().filter(|a| !a.starts_with('-')).cloned();
    match inv.name.as_str() {
        "new-item" | "ni" | "set-content" | "add-content" | "ac" | "out-file" | "clear-content"
        | "clc" | "remove-item" | "ri" | "move-item" | "mi" | "rename-item" | "rni" | "ren"
        | "copy-item" | "cpi" => paths.extend(powershell_writes(&inv.name, &inv.args)),
        "rm" | "touch" | "tee" | "truncate" | "mkdir" | "md" | "rmdir" | "rd" | "unlink"
        | "del" | "erase" | "rimraf" | "shred" | "srm" | "mv" | "move" => paths.extend(operands()),
        "chmod" | "chown" | "chgrp" => {
            // `chmod -x file`: the mode reads as an option, so every operand is a file.
            let mode_is_option = inv.args.iter().any(|a| {
                a.len() > 1 && a.starts_with('-') && a[1..].chars().all(|c| "rwxXst".contains(c))
            });
            paths.extend(operands().skip(usize::from(!mode_is_option)));
        }
        "cp" | "copy" | "ln" | "xcopy" => paths.extend(copy_writes(&inv.args)),
        "rsync" => paths.extend(operands().next_back().filter(|to| !is_remote(to))),
        "robocopy" => paths.extend(operands().nth(1)),
        "dd" => paths.extend(operands().filter_map(|a| a.strip_prefix("of=").map(str::to_owned))),
        "curl" => paths.extend(values_of(&inv.args, &["-o", "--output", "--output-dir"])),
        "wget" => paths.extend(values_of(&inv.args, &["-O", "--output-document", "-P"])),
        "tar" => paths.extend(values_of(&inv.args, &["-C", "--directory"])),
        "unzip" => paths.extend(values_of(&inv.args, &["-d"])),
        "sort" => paths.extend(values_of(&inv.args, &["-o", "--output"])),
        "iwr" | "invoke-webrequest" | "irm" | "invoke-restmethod" => {
            paths.extend(values_of(&inv.args, &["-OutFile", "-outfile", "-Outfile"]));
        }
        "git" => paths.extend(git_writes(&inv.args)),
        "install" => paths.extend(install_writes(&inv.args)),
        "sed" | "perl" if inv.args.iter().any(|a| a.starts_with("-i") || a == "--in-place") => {
            paths.extend(operands().skip(1));
        }
        _ => {}
    }
    paths
}

/// `cp a b dir`: the destination, and in case it is a folder, the files that land in it.
fn copy_writes(args: &[String]) -> Vec<String> {
    if let Some(dir) = values_of(args, &["-t", "--target-directory"]).into_iter().next() {
        return vec![dir];
    }
    let mut operands: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let Some(to) = operands.pop() else {
        return Vec::new();
    };
    let into = operands.iter().filter_map(|from| from.rsplit(['/', '\\']).next());
    let landed: Vec<String> = into
        .filter(|name| !name.is_empty() && to.ends_with(['/', '\\']))
        .map(|name| format!("{to}{name}"))
        .collect();
    std::iter::once(to.clone()).chain(landed).collect()
}

/// New working copies: `git clone <url> [dir]`, `git init [dir]`, `git worktree add <dir>`.
fn git_writes(args: &[String]) -> Vec<String> {
    let Some((sub, rest)) = split_git_subcommand(args) else {
        return Vec::new();
    };
    let mut operands = rest.iter().filter(|a| !a.starts_with('-')).cloned();
    let dir = match sub {
        "clone" => operands.nth(1),
        "init" => operands.next(),
        "worktree" if operands.next().as_deref() == Some("add") => operands.next(),
        _ => None,
    };
    dir.into_iter().collect()
}

/// The words that follow any of `options`.
fn values_of(args: &[String], options: &[&str]) -> Vec<String> {
    let given = args.windows(2).filter(|w| options.contains(&w[0].as_str()));
    given.map(|w| w[1].clone()).collect()
}

/// `host:path`, and not a drive such as `C:`.
fn is_remote(path: &str) -> bool {
    path.find(':').is_some_and(|at| at > 1)
}

/// `install -d dir...` creates directories; otherwise the last of at least two operands is the
/// destination (`install -t dir` names it explicitly). `npx playwright install chromium` and
/// `npm install pkg` are not copies.
fn install_writes(args: &[String]) -> Vec<String> {
    if let Some(at) = args.iter().position(|a| a == "-t" || a == "--target-directory") {
        return args.get(at + 1).cloned().into_iter().collect();
    }
    let operands: Vec<String> = args.iter().filter(|a| !a.starts_with('-')).cloned().collect();
    if args.iter().any(|a| a == "-d" || a == "--directory") {
        return operands;
    }
    if operands.len() < 2 {
        Vec::new()
    } else {
        operands.into_iter().next_back().into_iter().collect()
    }
}

#[cfg(test)]
mod tests;
