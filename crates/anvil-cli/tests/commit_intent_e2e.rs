//! A commit that quietly removes files, end to end: the accident behind the check was a
//! `test(...)` commit that also dropped 655 files an earlier command had taken out of the index.
//! The `commit-msg` git hook stops it, and without git hooks `PreToolUse` refuses the agent's
//! `git commit`.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

const FILES: usize = 40;

struct Repo {
    dir: TempDir,
    home: TempDir,
}

impl Repo {
    /// A repository with `FILES` committed notes, initialised with `init_flags`.
    fn new(init_flags: &[&str]) -> Self {
        let repo = Self { dir: TempDir::new().expect("repo"), home: TempDir::new().expect("home") };
        let root = repo.root();
        repo.git_ok(&["init", "-q"]);
        repo.git_ok(&["config", "user.name", "Reviewer"]);
        repo.git_ok(&["config", "user.email", "reviewer@example.com"]);
        fs::create_dir_all(root.join("notes")).expect("mkdir");
        for i in 0..FILES {
            fs::write(root.join(format!("notes/n{i}.md")), format!("# Note {i}\n")).expect("note");
        }
        fs::write(root.join("README.md"), "# Shop\n").expect("readme");
        let mut args =
            vec!["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"];
        args.extend(init_flags);
        let out = repo.anvil(&args, None);
        assert!(out.status.success(), "init: {}", String::from_utf8_lossy(&out.stderr));
        repo.git_ok(&["add", "-A"]);
        repo.git_ok(&["commit", "-qm", "base"]);
        repo
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    /// `program` with the binary under test first on `PATH`, as the git hooks look it up.
    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let bin = Path::new(env!("CARGO_BIN_EXE_anvil")).parent().expect("bin dir").to_path_buf();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let dirs: Vec<PathBuf> = std::iter::once(bin).chain(std::env::split_paths(&path)).collect();
        let mut command = Command::new(program);
        command
            .current_dir(self.root())
            .env("PATH", std::env::join_paths(dirs).expect("PATH"))
            .env("ANVIL_HOME", self.home.path())
            .env("NO_COLOR", "1")
            .env("ANVIL_NO_AUTO_DAEMON", "1")
            .env("ANVIL_LANG", "en");
        command
    }

    fn git(&self, args: &[&str]) -> Output {
        self.command("git").args(args).output().expect("git")
    }

    fn git_ok(&self, args: &[&str]) -> String {
        let out = self.git(args);
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn anvil(&self, args: &[&str], stdin: Option<&str>) -> Output {
        let mut child = self
            .command(env!("CARGO_BIN_EXE_anvil"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn anvil");
        if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
            pipe.write_all(text.as_bytes()).expect("stdin");
        }
        child.wait_with_output().expect("wait")
    }

    /// Something takes the notes out of the index, and the agent stages its own small change.
    fn drop_notes_and_edit(&self) {
        self.git_ok(&["rm", "-r", "-q", "--cached", "notes"]);
        fs::write(self.root().join("README.md"), "# Shop 2\n").expect("readme");
        self.git_ok(&["add", "README.md"]);
    }

    fn tracked_notes(&self) -> usize {
        self.git_ok(&["ls-tree", "-r", "--name-only", "HEAD", "notes"]).lines().count()
    }

    fn hook(&self, name: &str) -> PathBuf {
        self.root().join(".git/hooks").join(name)
    }
}

#[test]
fn the_commit_msg_hook_stops_a_commit_that_drops_files_silently() {
    let repo = Repo::new(&["--git-hooks"]);
    repo.drop_notes_and_edit();

    let out = repo.git(&["commit", "-qm", "test(readme): cover the title"]);
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!out.status.success(), "the commit went through: {text}");
    assert!(text.contains(&format!("removes {FILES} files")), "{text}");
    assert!(text.contains("`notes/`") && text.contains("still on disk"), "{text}");
    assert_eq!(repo.tracked_notes(), FILES, "nothing was committed");

    repo.git_ok(&["restore", "--staged", "--", "notes"]);
    repo.git_ok(&["commit", "-qm", "test(readme): cover the title"]);
    assert_eq!(repo.tracked_notes(), FILES, "only the real change is in the commit");

    repo.git_ok(&["rm", "-r", "-q", "notes"]);
    let message = format!("chore: drop the old notes\n\nRemoves: {FILES} files");
    repo.git_ok(&["commit", "-qm", &message]);
    assert_eq!(repo.tracked_notes(), 0, "stated, so it goes through");
}

#[test]
fn without_git_hooks_the_agents_commit_is_refused_before_it_runs() {
    let repo = Repo::new(&[]);
    assert!(!repo.hook("commit-msg").exists(), "git hooks are opt-in");
    repo.drop_notes_and_edit();
    let decide = |command: &str| {
        let payload = json!({
            "session_id": "intent",
            "cwd": repo.root().to_string_lossy(),
            "tool_name": "Bash",
            "tool_input": { "command": command },
        });
        let out =
            repo.anvil(&["hook", "PreToolUse", "--adapter", "claude"], Some(&payload.to_string()));
        let value: Value = serde_json::from_slice(&out.stdout).expect("hook JSON");
        let specific = &value["hookSpecificOutput"];
        (
            specific["permissionDecision"].as_str().unwrap_or("none").to_owned(),
            specific["permissionDecisionReason"].as_str().unwrap_or_default().to_owned(),
        )
    };
    let (decision, reason) = decide("git commit -m 'test(readme): cover the title'");
    assert_eq!(decision, "deny", "{reason}");
    assert!(reason.contains(&format!("`Removes: {FILES} files`")), "{reason}");
    let (decision, reason) = decide(&format!("git commit -m 'chore: untrack {FILES} notes'"));
    assert_ne!(decision, "deny", "{reason}");
}

#[test]
fn sync_brings_the_new_hook_only_where_git_hooks_were_accepted() {
    let repo = Repo::new(&["--git-hooks"]);
    fs::remove_file(repo.hook("commit-msg")).expect("as an older anvil left it");
    let out = repo.anvil(&["sync"], None);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let hook = fs::read_to_string(repo.hook("commit-msg")).expect("commit-msg");
    assert!(hook.contains("anvil check --commit-msg \"$1\""), "{hook}");

    let without = Repo::new(&[]);
    assert!(without.anvil(&["sync"], None).status.success());
    assert!(!without.hook("commit-msg").exists() && !without.hook("pre-commit").exists());
}

#[test]
fn the_users_own_commit_msg_hook_is_kept() {
    let repo = Repo::new(&[]);
    fs::create_dir_all(repo.root().join(".git/hooks")).expect("mkdir");
    fs::write(repo.hook("commit-msg"), "#!/bin/sh\necho mine >&2\n").expect("hook");
    for _ in 0..2 {
        assert!(repo.anvil(&["hook", "install-git"], None).status.success());
    }
    let hook = fs::read_to_string(repo.hook("commit-msg")).expect("read");
    assert!(hook.starts_with("#!/bin/sh\necho mine >&2\n"), "{hook}");
    assert_eq!(hook.matches("# anvil:commit-msg:start").count(), 1, "{hook}");
}
