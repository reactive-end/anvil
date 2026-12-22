//! The guard's self-protection: the agent must not be able to relax the rules that judge it, so a
//! change to them always needs the user, whatever the configured decisions say.
//!
//! Files are matched by where a command would write, never by the text it writes, and reading them
//! is always fine.

mod commands;
mod host_settings;

use std::path::Path;

use anvil_adapters::contract::NormalizedHookInput;

use super::super::payload::{extract_rel_file, is_mutating_file_tool, strip_tool_namespace};
use super::super::shell::dirs::{join, normalize, with_directories};
use super::super::shell::expand::{self, Invocation, string_literals};
use super::super::shell::git::split_git_subcommand;
use super::super::shell::targets::Site;
use super::super::shell::writes::raw_writes;
use super::inputs::{GuardText, TextKind, collect_strings, is_mcp_tool};

const GUARD: &str = "changing the security guard settings";
const RULES: &str = "changing the project's governed rules directly (`anvil ratchet` manages them)";
const BINARY: &str = "removing Anvil itself, which runs the guard";
const HOST: &str = "changing the settings that run Anvil's hooks";
const GIT_HOOKS: &str = "disabling the repository's git hooks";

/// Files that decide what the guard allows: the repository config and its last valid copy, the MCP
/// proxy policy, the safe-mode switch, and the planted canary.
const GUARD_FILES: &[&str] = &[
    ".harness/config.json",
    anvil_core::config::LAST_GOOD_FILE,
    ".harness/mcp-proxy.json",
    anvil_core::safe_mode::STATE_FILE,
    anvil_core::canary::STATE_FILE,
];
/// Agent settings that hold the hooks through which the guard runs.
const HOST_FILES: &[&str] = &[".claude/settings.json", ".claude/settings.local.json"];
const RULES_DIR: &str = ".harness/rules";
const GIT_HOOKS_DIR: &str = ".git/hooks";
/// Folders whose removal takes protected files with them.
const PROTECTED_DIRS: &[(&str, &str)] =
    &[(".harness", GUARD), (".claude", HOST), (RULES_DIR, RULES), (GIT_HOOKS_DIR, GIT_HOOKS)];
/// Where `cargo install` and the installers put the binary the hooks run.
const BINARY_PATHS: &[&str] = &["/bin/anvil", "/bin/anvil.exe"];
/// The folder names a protected path starts from, in this repository or one next to it.
const ANCHORS: &[&str] = &[".harness", ".claude", ".git"];
/// Programs that take away what their operands name.
const REMOVERS: &[&str] = &[
    "rm",
    "rmdir",
    "rd",
    "del",
    "erase",
    "unlink",
    "shred",
    "srm",
    "rimraf",
    "mv",
    "move",
    "move-item",
    "mi",
    "remove-item",
    "ri",
    "rename-item",
    "rni",
    "ren",
];
const CODE_WRITES: &[&str] = &[
    "'w'", "\"w\"", "'a'", "\"a\"", "'w+'", "'r+'", "write", "dump(", "unlink", "remove(",
    "rename", "rmtree", "rmSync", "copy",
];

/// Explains why the call touches the guard's own configuration, or `None` when it does not.
pub fn describe(
    root: &Path,
    session: &str,
    input: &NormalizedHookInput,
    texts: &[GuardText<'_>],
) -> Option<&'static str> {
    let shell = texts.iter().filter(|t| t.kind == TextKind::Shell);
    shell
        .into_iter()
        .find_map(|t| describe_shell(root, session, t.text))
        .or_else(|| describe_file_tool(root, input))
}

fn describe_shell(root: &Path, session: &str, cmd: &str) -> Option<&'static str> {
    let expansion = expand::expand(cmd);
    if let Some(reserved) = commands::describe(&expansion) {
        return Some(reserved);
    }
    let lower = cmd.to_ascii_lowercase();
    let near = ANCHORS.iter().any(|anchor| lower.contains(anchor)) || lower.contains("anvil");
    if !near && !names_anchor(session) {
        return None;
    }
    with_directories(&expansion.invocations).into_iter().find_map(|(inv, dir)| {
        let place = Place { site: Site::new(root, ""), session, dir: dir.as_deref() };
        place.describe(inv)
    })
}

fn names_anchor(path: &str) -> bool {
    path.split('/').any(|part| ANCHORS.contains(&part))
}

/// The directory a command runs in, to resolve what it writes.
struct Place<'a> {
    site: Site<'a>,
    session: &'a str,
    /// Relative to the session's, absolute, or `None` when only the shell knows it.
    dir: Option<&'a str>,
}

impl Place<'_> {
    fn describe(&self, inv: &Invocation) -> Option<&'static str> {
        let removes = REMOVERS.contains(&inv.name.as_str());
        let written = raw_writes(inv).iter().find_map(|raw| self.judge(raw, removes));
        if written.is_some() || expand::is_wrapper(inv) {
            return written;
        }
        if inv.name == "git" {
            return self.describe_git(&inv.args);
        }
        if let Some(found) = inv.code.iter().find_map(|code| self.describe_code(code)) {
            return Some(found);
        }
        // A program not known to only read may write any guard file it is given.
        let names_guard_file =
            || inv.args.iter().chain(&inv.inputs).any(|arg| self.judge(arg, false) == Some(GUARD));
        (!commands::only_reads(inv) && names_guard_file()).then_some(GUARD)
    }

    /// `git checkout|restore|rm|mv|stash|clean -- <path>` rewrites or removes what it names.
    fn describe_git(&self, args: &[String]) -> Option<&'static str> {
        let (sub, rest) = split_git_subcommand(args)?;
        let has = |flag: &str| rest.iter().any(|a| a == flag);
        let index_only = has("--cached") || (has("--staged") && !has("--worktree"));
        if commands::git_only_reads(sub) || index_only {
            return None;
        }
        let from = args.windows(2).find(|w| w[0] == "-C").map(|w| w[1].as_str());
        let dir = match from {
            Some(from) => join(self.dir, from),
            None => self.dir.map(str::to_owned),
        };
        let place = Place { site: self.site, session: self.session, dir: dir.as_deref() };
        rest.iter().filter(|a| !a.starts_with('-')).find_map(|raw| place.judge(raw, true))
    }

    fn describe_code(&self, code: &str) -> Option<&'static str> {
        let writes = CODE_WRITES.iter().any(|marker| code.contains(marker));
        writes
            .then(|| string_literals(code).iter().find_map(|literal| self.judge(literal, false)))
            .flatten()
    }

    /// What `raw` protects, when writing it (or, for `removes`, taking it away) would change it.
    fn judge(&self, raw: &str, removes: bool) -> Option<&'static str> {
        let raw = raw.trim();
        let resolved = join(self.dir, raw).and_then(|path| join(Some(self.session), &path));
        let path = match resolved {
            Some(path) => path,
            // After a `cd` nobody can follow, a bare name may be anywhere: assume the worst.
            None if self.dir.is_none() && !raw.contains(['/', '\\', '$']) => {
                format!(".harness/{raw}")
            }
            None => normalize(&raw.replace('\\', "/")),
        };
        if self.site.is_foreign_scratch(&path) {
            return None;
        }
        classify(&path, removes)
    }
}

/// What the file or folder at `path` protects. The path may lie in another repository of the same
/// workspace, so only the part from `.harness`, `.claude`, or `.git` on counts.
fn classify(path: &str, removes: bool) -> Option<&'static str> {
    let lower = path.to_ascii_lowercase();
    if removes && BINARY_PATHS.iter().any(|binary| lower.ends_with(binary)) {
        return Some(BINARY);
    }
    let parts: Vec<&str> = lower.split('/').collect();
    let anchored = parts
        .iter()
        .enumerate()
        // `$dir.harness/config.json`: the variable is glued to the folder's name.
        .filter_map(|(at, part)| ANCHORS.iter().find(|a| part.ends_with(**a)).map(|a| (at, *a)));
    anchored
        .map(|(at, anchor)| {
            let rest = parts[at + 1..].join("/");
            if rest.is_empty() { anchor.to_owned() } else { format!("{anchor}/{rest}") }
        })
        .find_map(|path| classify_anchored(&path, removes))
}

fn classify_anchored(path: &str, removes: bool) -> Option<&'static str> {
    let files = GUARD_FILES
        .iter()
        .map(|file| (*file, GUARD))
        .chain(HOST_FILES.iter().map(|file| (*file, HOST)));
    for (file, reason) in files {
        if path == file || (path.contains(['*', '?', '[', '{']) && glob_reaches(path, file)) {
            return Some(reason);
        }
    }
    for (dir, reason) in [(RULES_DIR, RULES), (GIT_HOOKS_DIR, GIT_HOOKS)] {
        let inside = path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'));
        if inside && !path.ends_with(".sample") {
            return Some(reason);
        }
    }
    PROTECTED_DIRS.iter().find(|(dir, _)| removes && path == *dir).map(|(_, reason)| *reason)
}

/// Whether the pattern `glob` can match `file`, compared segment by segment.
fn glob_reaches(glob: &str, file: &str) -> bool {
    let mut names = file.split('/');
    for segment in glob.split('/') {
        if segment == "**" {
            return true;
        }
        if !names.next().is_some_and(|name| segment_reaches(segment, name)) {
            return false;
        }
    }
    names.next().is_none()
}

/// Whether one path segment of a pattern can match `name`. A `[set]` or `{a,b}` counts as any text
/// up to the last bracket that closes it, so the answer is `false` only when no reading matches.
fn segment_reaches(pattern: &str, name: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    // Which lengths of `name` the pattern read so far can match.
    let mut reached = vec![false; name.len() + 1];
    reached[0] = true;
    let mut rest = pattern.chars();
    while let Some(next) = rest.next() {
        let closer = match next {
            '{' => Some('}'),
            '[' => Some(']'),
            _ => None,
        };
        if let Some(closer) = closer {
            let left = rest.as_str();
            rest = left.rfind(closer).map_or("", |at| &left[at + 1..]).chars();
        }
        if next == '*' || closer.is_some() {
            let first = reached.iter().position(|hit| *hit).unwrap_or(reached.len());
            reached[first..].fill(true);
            continue;
        }
        for at in (0..name.len()).rev() {
            reached[at + 1] = reached[at] && (next == '?' || next == name[at]);
        }
        reached[0] = false;
    }
    reached[name.len()]
}

/// A file tool, or an MCP tool that writes, moves, or deletes files, aimed at a protected path.
fn describe_file_tool(root: &Path, input: &NormalizedHookInput) -> Option<&'static str> {
    let tool = input.tool_name.as_deref();
    if is_mutating_file_tool(tool) {
        let rel = extract_rel_file(root, input.tool_input.as_ref())?;
        let found = classify(&rel, false)?;
        let harmless =
            found == HOST && !host_settings::weakens_hooks(root, &rel, input.tool_input.as_ref());
        return (!harmless).then_some(found);
    }
    let bare = strip_tool_namespace(tool)?.to_ascii_lowercase();
    let changes = ["move", "delete", "remove", "rename", "create", "write", "edit", "patch"]
        .iter()
        .any(|verb| bare.contains(verb));
    if !is_mcp_tool(tool) || !changes {
        return None;
    }
    let mut strings = Vec::new();
    collect_strings(input.tool_input.as_ref()?, 0, &mut strings);
    let paths = strings.iter().filter(|text| !text.contains(char::is_whitespace));
    paths.into_iter().find_map(|text| classify(&normalize(&text.replace('\\', "/")), true))
}

#[cfg(test)]
mod tests;
