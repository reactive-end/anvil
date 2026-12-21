//! Deletions that reach further than routine cleanup: recursive ones, bulk ones fed by a listing or
//! a glob, `find` actions, mirroring copies, and permission changes outside the project.

use anvil_core::config::security_guard::GuardCategory;

use super::super::Risk;
use super::super::command_name;
use super::super::expand::Invocation;
use super::super::targets::{Reach, Site};
use super::listing::Listing;

const OUT_OF_BOUNDS: &str =
    "recursive deletion of the root, home, working tree, `.git`, or a path outside the repository";
const PIPED: &str = "bulk recursive deletion of piped paths";
const PIPED_FILES: &str = "bulk deletion of the files a listing prints";
const LOSES_WORK: &str = "recursive deletion of files git tracks or has not saved yet (only ignored build output is routine)";
const GLOB_OUTSIDE: &str = "deleting files outside the repository by pattern";
const GLOB_WORK: &str = "bulk deletion of files git tracks or has not saved yet, by pattern";
const FIND: &str = "bulk deletion through `find`";
const MIRROR: &str =
    "mirroring a folder, which deletes what the destination has and the source lacks";
const TO_NULL: &str = "moving files to the null device, which deletes them";
const PERMISSIONS: &str = "recursive permission changes outside the repository";

/// Files a pattern may match before deleting them counts as bulk.
const BULK_FILES: usize = 10;
/// Programs that destroy the files they are given.
const DESTROYERS: &[&str] = &["rm", "shred", "unlink", "remove-item", "del", "rmdir", "srm"];

const fn risk(desc: &'static str) -> Risk {
    Risk::new(GuardCategory::Filesystem, desc)
}

const fn catastrophe(desc: &'static str) -> Risk {
    Risk::catastrophic(GuardCategory::Filesystem, desc)
}

/// A deletion command split into its recursive flag and operands.
struct Deletion {
    recursive: bool,
    targets: Vec<String>,
}

/// Describes why `inv` deletes too much, or `None` when it is routine.
pub fn describe(site: &Site<'_>, inv: &Invocation) -> Option<Risk> {
    if inv.name.contains("io.directory]::delete") {
        return Some(catastrophe("recursive directory deletion through .NET"));
    }
    match inv.name.as_str() {
        "find" | "fd" | "fdfind" => return describe_find(site, inv),
        "robocopy" | "rsync" => return describe_mirror(site, inv),
        "mv" | "move" | "move-item" | "mi" => return describe_move(site, inv),
        "chmod" | "chown" | "chgrp" | "icacls" | "takeown" => {
            return describe_permissions(site, inv);
        }
        _ => {}
    }
    if inv.args.iter().any(|a| a == "--no-preserve-root") {
        return Some(catastrophe("recursive deletion near filesystem root (`rm -rf /`)"));
    }
    let del = parse_deletion(inv)?;
    if inv.fed_by_pipe && del.targets.iter().all(|t| is_placeholder(t)) {
        return describe_piped(site, inv, del.recursive);
    }
    if del.recursive { judge_targets(site, &del.targets) } else { judge_globs(site, &del.targets) }
}

/// `(Get-Item ~).Delete($true)`: the object the method runs on is the command before it.
pub fn describe_method(site: &Site<'_>, object: &Invocation) -> Option<Risk> {
    let names_item = matches!(
        object.name.as_str(),
        "get-item" | "gi" | "get-childitem" | "gci" | "resolve-path"
    );
    let targets: Vec<String> =
        object.args.iter().filter(|a| !a.starts_with('-')).cloned().collect();
    names_item.then(|| judge_targets(site, &targets)).flatten()
}

fn judge_targets(site: &Site<'_>, targets: &[String]) -> Option<Risk> {
    if targets.iter().any(|t| site.is_dangerous(t)) {
        return Some(catastrophe(OUT_OF_BOUNDS));
    }
    targets.iter().any(|t| site.work_files(t) > 0).then_some(risk(LOSES_WORK))
}

fn judge_globs(site: &Site<'_>, targets: &[String]) -> Option<Risk> {
    let globs: Vec<&String> = targets.iter().filter(|t| t.contains(['*', '?'])).collect();
    if globs.iter().any(|t| site.reach(t) == Reach::Outside) {
        return Some(catastrophe(GLOB_OUTSIDE));
    }
    let files: usize = globs.iter().map(|t| site.work_files(t)).sum();
    (files > BULK_FILES).then_some(risk(GLOB_WORK))
}

/// The operand `xargs`, `parallel`, or a `ForEach-Object` block replaces with each piped name.
fn is_placeholder(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    lower.contains("{}") || lower.starts_with("$_") || lower.starts_with("$psitem")
}

fn describe_piped(site: &Site<'_>, inv: &Invocation, recursive: bool) -> Option<Risk> {
    let listing = inv.piped_from.as_ref().and_then(|(name, args)| Listing::of(name, args));
    let found = listing.as_ref().and_then(|l| judge_listing(site, l));
    if recursive {
        let everywhere = found.is_some_and(|r| r.catastrophic);
        return Some(if everywhere { catastrophe(PIPED) } else { risk(PIPED) });
    }
    found.map(|r| Risk { desc: PIPED_FILES, ..r })
}

/// What deleting everything a listing names would reach: nothing but what a filter picks inside the
/// project is routine.
fn judge_listing(site: &Site<'_>, listing: &Listing) -> Option<Risk> {
    let starts = &listing.starts;
    if starts.iter().any(|s| site.reach(s) == Reach::Outside) {
        return Some(catastrophe(FIND));
    }
    if listing.filtered {
        return None;
    }
    if starts.iter().any(|s| site.is_dangerous(s)) {
        return Some(catastrophe(FIND));
    }
    starts.iter().any(|s| site.work_files(s) > 0).then_some(risk(FIND))
}

fn describe_find(site: &Site<'_>, inv: &Invocation) -> Option<Risk> {
    let args = &inv.args;
    let destroys = args.iter().any(|a| a == "-delete")
        || args.iter().enumerate().any(|(at, flag)| {
            matches!(
                flag.as_str(),
                "-exec" | "-execdir" | "-ok" | "-okdir" | "-x" | "-X" | "--exec" | "--exec-batch"
            ) && runs_destroyer(&args[at + 1..])
        });
    let listing = destroys.then(|| Listing::of(&inv.name, args)).flatten()?;
    judge_listing(site, &listing)
}

/// `rm {} +`, `sudo rm {}`, `sh -c 'rm "$1"' _ {}`.
fn runs_destroyer(words: &[String]) -> bool {
    let program: Vec<&String> =
        words.iter().take_while(|w| !matches!(w.as_str(), ";" | "\\;" | "+")).collect();
    let destroys = |word: &str| DESTROYERS.contains(&command_name(word).as_str());
    match program.first() {
        Some(first) if destroys(first) => true,
        Some(first) if matches!(command_name(first).as_str(), "sudo" | "doas" | "env") => {
            program[1..].iter().any(|w| destroys(w))
        }
        Some(_) => program.windows(2).any(|w| {
            w[0].starts_with('-')
                && w[0].ends_with('c')
                && w[1].split(|c: char| c.is_whitespace() || ";|&".contains(c)).any(destroys)
        }),
        None => false,
    }
}

/// `robocopy <src> <dst> /MIR` and `rsync --delete <src> <dst>` empty the destination of whatever
/// the source lacks. A remote destination belongs to the deployment, not to this machine.
fn describe_mirror(site: &Site<'_>, inv: &Invocation) -> Option<Risk> {
    let lower: Vec<String> = inv.args.iter().map(|a| a.to_ascii_lowercase()).collect();
    let is_robocopy = inv.name == "robocopy";
    let mirrors = if is_robocopy {
        lower.iter().any(|a| a == "/mir" || a == "/purge")
    } else {
        lower.iter().any(|a| a.starts_with("--delete") || a == "--del")
            && !lower.iter().any(|a| a == "--dry-run" || (is_cluster(a) && a.contains('n')))
    };
    if !mirrors {
        return None;
    }
    let mut operands = inv.args.iter().filter(|a| !a.starts_with('-'));
    let destination = if is_robocopy { operands.nth(1) } else { operands.next_back() }?;
    let remote = !is_robocopy && destination.find(':').is_some_and(|at| at > 1);
    if remote {
        return None;
    }
    if site.is_dangerous(destination) {
        return Some(catastrophe(MIRROR));
    }
    (site.work_files(destination) > 0).then_some(risk(MIRROR))
}

fn describe_move(site: &Site<'_>, inv: &Invocation) -> Option<Risk> {
    let operands: Vec<&String> = inv.args.iter().filter(|a| !a.starts_with('-')).collect();
    let (destination, sources) = operands.split_last()?;
    let discards =
        matches!(destination.to_ascii_lowercase().as_str(), "/dev/null" | "nul" | "$null");
    if !discards || sources.is_empty() {
        return None;
    }
    let dangerous = sources.iter().any(|s| site.is_dangerous(s));
    Some(if dangerous { catastrophe(TO_NULL) } else { risk(TO_NULL) })
}

fn describe_permissions(site: &Site<'_>, inv: &Invocation) -> Option<Risk> {
    let recursive = inv.args.iter().any(|a| {
        a == "--recursive"
            || (is_cluster(a) && a.contains('R'))
            || a.eq_ignore_ascii_case("/t")
            || a.eq_ignore_ascii_case("/r")
    });
    // The mode or owner comes first and is no path; `icacls` and `takeown` start with the path.
    let skip = usize::from(!matches!(inv.name.as_str(), "icacls" | "takeown"));
    let outside = inv
        .args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .skip(skip)
        .any(|t| site.reach(t) == Reach::Outside);
    (recursive && outside).then_some(catastrophe(PERMISSIONS))
}

fn is_cluster(arg: &str) -> bool {
    arg.len() > 1 && arg.starts_with('-') && arg[1..].chars().all(|c| c.is_ascii_alphabetic())
}

fn parse_deletion(inv: &Invocation) -> Option<Deletion> {
    let is_windows_delete = matches!(inv.name.as_str(), "rd" | "rmdir" | "del" | "erase");
    if !is_windows_delete
        && !matches!(inv.name.as_str(), "rm" | "remove-item" | "ri" | "rimraf" | "srm")
    {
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
pub fn expand_braces(word: &str) -> Vec<String> {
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
