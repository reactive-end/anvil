//! When each file was last committed, read from one `git log`.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use rustc_hash::FxHashMap;

/// Commit times in milliseconds, oldest first.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CommitTimes {
    pub all: Vec<i64>,
    pub by_file: FxHashMap<String, Vec<i64>>,
}

/// The commits of the current branch, and the files each one touched.
pub fn commit_times(root: &Path) -> Result<CommitTimes> {
    let out = Command::new("git")
        .args(["-c", "core.quotepath=off", "log", "--reverse", "--no-renames", "--name-only"])
        .arg("--format=%x00%ct")
        .current_dir(root)
        .output()
        .context("failed to run git log")?;
    if !out.status.success() {
        bail!("git log failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(parse(&String::from_utf8_lossy(&out.stdout)))
}

fn parse(log: &str) -> CommitTimes {
    let mut times = CommitTimes::default();
    for commit in log.split('\0') {
        let mut lines = commit.lines().map(str::trim).filter(|line| !line.is_empty());
        let Some(at) = lines.next().and_then(|line| line.parse::<i64>().ok()) else { continue };
        let at = at * 1000;
        times.all.push(at);
        for file in lines {
            times.by_file.entry(file.to_owned()).or_default().push(at);
        }
    }
    times.all.sort_unstable();
    times
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_file_gets_the_times_of_its_commits() {
        let times = parse("\u{0}100\n\nsrc/a.rs\nsrc/b.rs\n\u{0}200\n\u{0}300\n\nsrc/a.rs\n");
        assert_eq!(times.all, [100_000, 200_000, 300_000]);
        assert_eq!(times.by_file["src/a.rs"], [100_000, 300_000]);
        assert_eq!(times.by_file["src/b.rs"], [100_000]);
        assert_eq!(parse(""), CommitTimes::default());
    }
}
