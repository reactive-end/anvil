//! Deletions written in inline interpreter source (`python -c`, `node -e`, heredocs).

use anvil_core::config::security_guard::GuardCategory;

use super::super::Risk;
use super::super::expand::string_literals;
use super::super::targets::{Reach, Site};

const RECURSIVE_DELETES: &[&str] = &[
    "rmtree",
    "rmSync",
    "rmdirSync",
    "rm_rf",
    "rm_r(",
    "rimraf",
    "fs.rm(",
    "rmdir(",
    "removeSync",
    "remove_dir_all",
    "deleteRecursively",
    "delete_tree",
];
const FILE_DELETES: &[&str] =
    &["unlink", "os.remove", "os.rmdir", "File.delete", "FileUtils.rm", "Deno.remove", "fs.remove"];
/// Expressions that name the home directory without a path literal (`require('os').homedir()`,
/// `Path.home()`), so a deletion aimed at them is as dangerous as `~`.
const HOME_EXPRESSIONS: &[&str] = &[
    "homedir()",
    "Path.home()",
    "expanduser(",
    "process.env.HOME",
    "process.env.USERPROFILE",
    "os.environ['HOME']",
    "os.environ[\"HOME\"]",
    "os.environ['USERPROFILE']",
    "os.environ[\"USERPROFILE\"]",
    "getenv('HOME')",
    "getenv(\"HOME\")",
    "getenv('USERPROFILE')",
    "getenv(\"USERPROFILE\")",
    "Dir.home",
    "ENV['HOME']",
    "ENV[\"HOME\"]",
    "home_dir()",
];

/// Describes a deletion in `code` that aims at a dangerous path, or `None`. Deleting a single file
/// counts only outside the repository.
pub fn describe(site: &Site<'_>, code: &str) -> Option<Risk> {
    let calls = |markers: &[&str]| markers.iter().any(|marker| code.contains(marker));
    let recursive = calls(RECURSIVE_DELETES);
    if !recursive && !calls(FILE_DELETES) {
        return None;
    }
    let aims_out = |lit: &String| match site.reach(lit) {
        Reach::Outside => looks_like_path(lit),
        Reach::WorkTree => recursive,
        Reach::Routine => false,
    };
    let dangerous = calls(HOME_EXPRESSIONS) || string_literals(code).iter().any(aims_out);
    dangerous.then_some(Risk::catastrophic(
        GuardCategory::Filesystem,
        "recursive deletion from inline code",
    ))
}

/// A literal that names a place rather than a word that happens to start like one.
fn looks_like_path(literal: &str) -> bool {
    !literal.trim().contains(char::is_whitespace) || literal.contains(['/', '\\'])
}
