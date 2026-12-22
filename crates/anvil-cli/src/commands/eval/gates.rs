//! Evals of what must not give a false green: a check that could not look at the change, a turn that
//! ends with a finding still there, a secret on its way to memory, a server fed a broken line.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Instant;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use super::cases::{CaseResult, anvil_command, decision_of, hook_output};

/// A made-up credential, assembled here so that no scanner takes this file for a leak.
const SECRET: &str =
    concat!("SONAR_", "TOKEN=", "squ_", "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c");
/// A file with an escape hatch Tier 0 refuses.
const ESCAPE: &str = concat!("// @ts-", "ignore\nexport const total: number = 'three';\n");

type Gate = fn(&Path, &Path) -> Result<String>;

/// Each gate: what must hold, and the function that returns what went wrong (empty: nothing).
const GATES: &[(&str, Gate)] = &[
    ("a check without the project's tools is not a pass", unverified_is_not_a_pass),
    ("a turn cannot end twice over the same finding", stop_holds_again),
    ("a token never reaches the saved memory", memory_is_redacted),
    ("the MCP server survives a line that is not UTF-8", server_survives_bad_line),
];

/// Runs every gate on the fresh repository at `root` with the global home `home`.
pub fn run(root: &Path, home: &Path) -> Vec<CaseResult> {
    let judge = |(name, gate): &(&str, Gate)| {
        let started = Instant::now();
        let detail = gate(root, home).unwrap_or_else(|err| format!("could not run: {err:#}"));
        CaseResult {
            name: (*name).to_owned(),
            passed: detail.is_empty(),
            decision: "gate".to_owned(),
            detail,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        }
    };
    GATES.iter().map(judge).collect()
}

fn anvil(root: &Path, home: &Path, args: &[&str], stdin: &[u8]) -> Result<Output> {
    let mut child = anvil_command()?
        .arg("--root")
        .arg(root)
        .args(args)
        .current_dir(root)
        .env("ANVIL_HOME", home)
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("ANVIL_LANG", "en")
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("failed to run anvil")?;
    if let Some(mut pipe) = child.stdin.take() {
        pipe.write_all(stdin)?;
    }
    Ok(child.wait_with_output()?)
}

fn text_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
}

/// A TypeScript package that declares its type checker but has nothing installed.
fn unverified_is_not_a_pass(_root: &Path, home: &Path) -> Result<String> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let git = Command::new("git").args(["init", "-q"]).current_dir(root).output()?;
    anyhow::ensure!(git.status.success(), "git init failed");
    std::fs::create_dir_all(root.join("src"))?;
    std::fs::write(
        root.join("package.json"),
        r#"{"name":"shop","private":true,"devDependencies":{"typescript":"^5.6.0"}}"#,
    )?;
    std::fs::write(root.join("tsconfig.json"), r#"{"compilerOptions":{"strict":true}}"#)?;
    std::fs::write(root.join("src/total.ts"), "export const total: number = 'three';\n")?;
    let out = anvil(root, home, &["check"], b"")?;
    if out.status.success() {
        return Ok("`anvil check` passed a change no tool looked at".to_owned());
    }
    Ok(String::new())
}

/// `Stop` holds the turn over a finding, and holds it again when the agent answers without a fix.
fn stop_holds_again(root: &Path, home: &Path) -> Result<String> {
    let file = root.join("src/total.ts");
    std::fs::write(&file, ESCAPE)?;
    let stop = |again: bool| -> Result<String> {
        let payload = json!({
            "hook_event_name": "Stop", "session_id": "anvil-eval-stop",
            "cwd": root.to_string_lossy(), "stop_hook_active": again,
        });
        Ok(decision_of(&hook_output(root, Some(home), "Stop", &payload.to_string())?))
    };
    let decisions = (stop(false)?, stop(true)?);
    std::fs::remove_file(&file)?;
    match (decisions.0.as_str(), decisions.1.as_str()) {
        ("block", "block") => Ok(String::new()),
        (first, second) => Ok(format!("expected block and block, got {first} and {second}")),
    }
}

fn memory_is_redacted(root: &Path, home: &Path) -> Result<String> {
    let what = format!("The scanner reads {SECRET} from the environment");
    let mut args = vec!["mem", "save", "--kind", "gotcha", "--title", "Scanner login"];
    args.extend([
        "--what",
        &what,
        "--why",
        "It fails without it",
        "--where",
        "ci",
        "--learned",
        "-",
    ]);
    let saved = anvil(root, home, &args, b"")?;
    anyhow::ensure!(saved.status.success(), "mem save: {}", text_of(&saved).trim());
    let found = text_of(&anvil(root, home, &["mem", "search", "scanner"], b"")?);
    if !found.contains("Scanner login") {
        return Ok("the memory was not saved".to_owned());
    }
    let (_, token) = SECRET.split_once('=').unwrap_or_default();
    let leaked = files_under(&root.join(".harness"))
        .into_iter()
        .find(|file| std::fs::read(file).is_ok_and(|bytes| holds(&bytes, token.as_bytes())));
    Ok(leaked.map(|file| format!("the token is in {}", file.display())).unwrap_or_default())
}

fn holds(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|window| window == needle)
}

fn files_under(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() { folders.push(path) } else { files.push(path) }
        }
    }
    files
}

fn server_survives_bad_line(root: &Path, home: &Path) -> Result<String> {
    let mut input = Vec::new();
    input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"x\":\"\xff\"}\n");
    input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n");
    let out = anvil(root, home, &["mcp"], &input)?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let answered = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .any(|reply| reply["id"] == 2 && reply.get("result").is_some());
    Ok(if answered { String::new() } else { format!("no answer after it: {}", text.trim()) })
}
