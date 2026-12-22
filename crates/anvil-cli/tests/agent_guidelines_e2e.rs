//! Conformance review of the agent guidelines, end to end, in a repository set up by `anvil init`
//! for Claude Code: what the session is told (CLAUDE.md, skills) and what the hooks do for it.
//!
//! - Memory reaches the agent without the user asking: at session start, when it opens a file a
//!   memory is linked to, and when a prompt matches a memory older than the session window.
//! - Code lookups go graph -> docs -> grep: every way of searching the repository's text is
//!   answered with the graph first, including file lists piped into a searcher.
//! - The guards CLAUDE.md names answer their violations, and drift in the synced files is caught.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

const FORMATTERS: &str = "export function formatDate(d: Date): string {\n  return d.toISOString();\n}\n\nexport function formatMoney(n: number): string {\n  return n.toFixed(2);\n}\n";
const LOOKUP_ORDER: &str = "**Lookup order: graph -> docs -> code.**";
const SKILLS: &[&str] = &[
    "subagent-routing",
    "visual-qa",
    "ratchet-review",
    "memory-hygiene",
    "living-docs",
    "improve-prompt",
];
const MANAGED_START: &str = "<!-- anvil:managed:start -->";
const MANAGED_END: &str = "<!-- anvil:managed:end -->";
/// Memories saved after the target, enough to push it out of the 450-token session-start window.
const NEWER_MEMORIES: usize = 12;
const ROUNDING: &str = "Invoice totals round half to even";
const ROUNDING_PROMPT: &str = "fix how invoice totals round in formatMoney";
const FIND_THE_FORMATTER: &str = "look for the date formatter please";

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, text).expect("write");
}

fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("{}: {err}", path.display()))
        .replace('\r', "")
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(root).output().expect("git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// The `additionalContext` a Claude Code hook hands to the model.
fn context(out: &Value) -> String {
    out["hookSpecificOutput"]["additionalContext"].as_str().unwrap_or_default().to_owned()
}

fn decision(out: &Value) -> Option<&str> {
    out["hookSpecificOutput"]["permissionDecision"].as_str()
}

/// The text between the managed markers, or the whole text when it has none.
fn managed_block(text: &str) -> &str {
    let start = text.find(MANAGED_START).unwrap_or(0);
    let end = text.find(MANAGED_END).map_or(text.len(), |at| at + MANAGED_END.len());
    &text[start..end]
}

/// A git repository initialised for Claude Code, with a built graph and its own global `.anvil`.
struct Repo {
    dir: TempDir,
    home: TempDir,
}

impl Repo {
    fn new() -> Self {
        let repo = Self { dir: TempDir::new().expect("repo"), home: TempDir::new().expect("home") };
        let root = repo.root();
        git(root, &["init", "-q"]);
        git(root, &["config", "user.name", "Reviewer"]);
        git(root, &["config", "user.email", "reviewer@example.com"]);
        write(root, "src/format.ts", FORMATTERS);
        repo.ok(&["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"]);
        repo.ok(&["graph", "build"]);
        repo
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn run(&self, args: &[&str], stdin: Option<&str>) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_anvil"))
            .args(args)
            .current_dir(self.root())
            .env("ANVIL_HOME", self.home.path())
            .env("NO_COLOR", "1")
            .env("ANVIL_NO_AUTO_DAEMON", "1")
            .env("ANVIL_LANG", "en")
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

    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args, None);
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "anvil {args:?}: {text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        text
    }

    /// Runs the hook the synced settings register for `event`, with `fields` in the payload.
    fn hook(&self, event: &str, fields: Value) -> Value {
        let mut payload = json!({
            "hook_event_name": event,
            "session_id": "review",
            "cwd": self.root().to_string_lossy(),
        });
        if let (Some(obj), Value::Object(extra)) = (payload.as_object_mut(), fields) {
            obj.extend(extra);
        }
        let out = self.run(&["hook", event, "--adapter", "claude"], Some(&payload.to_string()));
        assert!(out.status.success(), "hook {event}: {}", String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice(&out.stdout).expect("hook JSON")
    }

    fn session_start(&self) -> String {
        context(&self.hook("SessionStart", json!({ "source": "startup" })))
    }

    /// Starts a new turn and returns what the prompt hook adds to it.
    fn prompt(&self, text: &str) -> String {
        context(&self.hook("UserPromptSubmit", json!({ "prompt": text })))
    }

    fn pre_tool(&self, tool: &str, input: Value) -> Value {
        self.hook("PreToolUse", json!({ "tool_name": tool, "tool_input": input }))
    }

    fn post_tool(&self, tool: &str, input: Value) -> String {
        let fields = json!({ "tool_name": tool, "tool_input": input, "tool_response": {} });
        context(&self.hook("PostToolUse", fields))
    }

    /// Saves a memory and returns its id.
    fn remember(&self, kind: &str, title: &str, topic: &str, extra: &[&str]) -> String {
        let what = format!("{title}: what an agent must know before it changes this area again.");
        let mut args =
            vec!["mem", "save", "--kind", kind, "--title", title, "--what", what.as_str()];
        args.extend([
            "--why",
            "Found in review.",
            "--where",
            "src",
            "--learned",
            "Check it first.",
        ]);
        args.extend(["--topic-key", topic]);
        args.extend_from_slice(extra);
        let out = self.ok(&args);
        out.split_whitespace().find_map(|t| t.strip_prefix("id=")).expect("id=").to_owned()
    }

    /// Saves the rounding gotcha, then enough newer ones to push it out of the session window.
    fn bury_the_rounding_gotcha(&self) {
        self.remember("gotcha", ROUNDING, "gotcha:invoice-rounding", &[]);
        for n in 0..NEWER_MEMORIES {
            let title = format!("Unrelated gotcha {n} about the build cache");
            self.remember("gotcha", &title, &format!("gotcha:filler-{n}"), &[]);
        }
        assert!(!self.session_start().contains(ROUNDING), "precondition: outside the window");
    }
}

// Wiring: what Claude Code is told and which hooks it runs.

#[test]
fn init_routes_every_session_and_tool_event_through_the_anvil_hooks() {
    let repo = Repo::new();
    let settings: Value =
        serde_json::from_str(&read(&repo.root().join(".claude/settings.json"))).expect("json");
    for (event, every_tool) in [
        ("SessionStart", false),
        ("UserPromptSubmit", false),
        ("PreToolUse", true),
        ("PostToolUse", true),
        ("Stop", false),
    ] {
        let entries = settings["hooks"][event].as_array();
        let entry = entries
            .and_then(|all| all.iter().find(|e| e["hooks"].to_string().contains("\"anvil hook ")))
            .unwrap_or_else(|| panic!("{event} runs no anvil hook: {settings}"));
        let matcher = entry["matcher"].as_str().unwrap_or_default();
        assert!(!every_tool || matcher == "*" || matcher.is_empty(), "{event}: {entry}");
    }
    let mcp: Value = serde_json::from_str(&read(&repo.root().join(".mcp.json"))).expect("json");
    assert_eq!(mcp["mcpServers"]["anvil"]["args"], json!(["mcp"]), "{mcp}");
}

#[test]
fn the_synced_claude_md_and_skills_carry_the_lookup_order() {
    let repo = Repo::new();
    let claude_md = read(&repo.root().join("CLAUDE.md"));
    assert!(claude_md.contains(LOOKUP_ORDER), "{claude_md}");
    assert!(claude_md.contains("`grep` last"), "{claude_md}");
    for skill in SKILLS {
        let path = repo.root().join(".claude/skills").join(skill).join("SKILL.md");
        assert!(path.is_file(), "{skill} is not synced");
    }
}

#[test]
fn every_command_the_synced_claude_md_names_exists() {
    let repo = Repo::new();
    let claude_md = read(&repo.root().join("CLAUDE.md"));
    let mut commands: Vec<Vec<&str>> = claude_md
        .split('`')
        .filter_map(|code| code.strip_prefix("anvil "))
        .map(|rest| {
            let is_name = |w: &&str| w.chars().all(|c| c.is_ascii_lowercase() || c == '-');
            rest.split(' ').take_while(|w| !w.starts_with('-') && is_name(w)).take(2).collect()
        })
        .filter(|words: &Vec<&str>| !words.is_empty())
        .collect();
    commands.sort();
    commands.dedup();
    assert!(commands.len() >= 10, "{commands:?}");
    for mut command in commands {
        let named = command.join(" ");
        command.push("--help");
        let out = repo.run(&command, None);
        assert!(out.status.success(), "`anvil {named}` does not exist");
    }
}

#[test]
fn claude_md_starts_every_task_with_a_memory_lookup() {
    let repo = Repo::new();
    let claude_md = read(&repo.root().join("CLAUDE.md"));
    let lifecycle = claude_md.lines().find(|l| l.contains("**Analyze")).expect("task loop");
    let analyze = &lifecycle[lifecycle.find("**Analyze").expect("Analyze")..];
    let first_step = analyze.split("->").next().unwrap_or_default();
    assert!(
        first_step.contains("mem_search") || first_step.contains("mem_context"),
        "the task loop never asks for a memory lookup before work starts: {first_step:?}"
    );
}

#[test]
fn doctor_reports_synced_files_that_drifted_from_the_templates() {
    let repo = Repo::new();
    let root = repo.root();
    write(root, "CLAUDE.md", &read(&root.join("CLAUDE.md")).replace(LOOKUP_ORDER, ""));
    fs::remove_dir_all(root.join(".claude/skills/living-docs")).expect("remove skill");
    let out = repo.run(&["doctor"], None);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let row = text.lines().find(|l| l.contains("adapters")).expect("adapters row");
    assert!(
        !row.starts_with("[OK]") && row.contains("anvil sync"),
        "a stale CLAUDE.md and a missing skill pass as healthy: {row}"
    );
}

#[test]
fn session_start_warns_when_the_instructions_are_out_of_date() {
    let repo = Repo::new();
    let root = repo.root();
    assert!(!repo.session_start().contains("[anvil-sync]"), "a fresh init is up to date");
    write(root, "CLAUDE.md", &read(&root.join("CLAUDE.md")).replace(LOOKUP_ORDER, ""));
    let context = repo.session_start();
    assert!(context.contains("[warn][anvil-sync]"), "{context}");
    assert!(context.contains("CLAUDE.md") && context.contains("`anvil sync`"), "{context}");
}

#[test]
fn sync_restores_a_drifted_block_and_a_missing_skill() {
    let repo = Repo::new();
    let root = repo.root();
    write(root, "CLAUDE.md", &read(&root.join("CLAUDE.md")).replace(LOOKUP_ORDER, ""));
    fs::remove_dir_all(root.join(".claude/skills/living-docs")).expect("remove skill");
    repo.ok(&["sync"]);
    assert!(read(&root.join("CLAUDE.md")).contains(LOOKUP_ORDER), "the block is restored");
    assert!(root.join(".claude/skills/living-docs/SKILL.md").is_file(), "the skill is restored");
}

#[test]
fn this_repository_runs_the_guidelines_it_ships() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut drifted = Vec::new();
    for (synced, template) in
        [("CLAUDE.md", "templates/CLAUDE.md"), ("AGENTS.md", "templates/AGENTS.md")]
    {
        let (have, want) = (read(&workspace.join(synced)), read(&workspace.join(template)));
        if managed_block(&have) != managed_block(&want) {
            drifted.push(synced.to_owned());
        }
    }
    for (dir, skill) in [".claude/skills", ".agents/skills"]
        .iter()
        .flat_map(|dir| SKILLS.iter().map(move |skill| (dir, skill)))
    {
        let synced = workspace.join(dir).join(skill).join("SKILL.md");
        let template = workspace.join("templates/skills").join(skill).join("SKILL.md");
        // Skills are local (gitignored), so a CI clone has none: compare the copies that exist.
        if synced.is_file() && read(&synced) != read(&template) {
            drifted.push(format!("{dir}/{skill}"));
        }
    }
    assert!(drifted.is_empty(), "out of date with templates/ (run `anvil sync`): {drifted:?}");
}

// Memory: what reaches the agent without the user asking for it.

#[test]
fn session_start_hands_every_kind_of_memory_to_the_model() {
    let repo = Repo::new();
    repo.remember("decision", "Totals are kept in integer cents", "decision:cents", &[]);
    repo.remember("gotcha", "formatDate drops the timezone", "gotcha:format-date-tz", &[]);
    repo.remember("domain", "Invoices close on the last business day", "domain:close", &[]);
    let context = repo.session_start();
    for line in [
        "[decision] Totals are kept in integer cents",
        "[gotcha] formatDate drops the timezone",
        "[domain] Invoices close on the last business day",
    ] {
        assert!(context.contains(line), "{line} missing: {context}");
    }
    assert!(context.contains("[anvil-graph]"), "the graph is announced too: {context}");
}

#[test]
fn session_start_says_how_to_open_the_memories_it_lists() {
    let repo = Repo::new();
    let id = repo.remember("gotcha", "formatDate drops the timezone", "gotcha:format-date-tz", &[]);
    let context = repo.session_start();
    assert!(context.contains("[gotcha] formatDate drops the timezone"), "{context}");
    assert!(
        context.contains("mem_get")
            && (context.contains(&id) || context.contains("gotcha:format-date-tz")),
        "only titles: the agent is not told how to read the body: {context}"
    );
}

#[test]
fn reading_a_file_brings_up_the_memories_linked_to_it() {
    let repo = Repo::new();
    let title = "formatDate drops the timezone";
    repo.remember("gotcha", title, "gotcha:format-date-tz", &["--files", "src/format.ts"]);
    let file = repo.root().join("src/format.ts");
    let read = repo.post_tool("Read", json!({ "file_path": file.to_string_lossy() }));
    assert!(read.contains(title), "the gotcha linked to the file is not surfaced: {read:?}");
}

#[test]
fn a_prompt_recalls_a_matching_memory_older_than_the_session_window() {
    let repo = Repo::new();
    repo.bury_the_rounding_gotcha();
    let context = repo.prompt(ROUNDING_PROMPT);
    assert!(context.contains(ROUNDING), "default settings recall nothing per prompt: {context:?}");
}

#[test]
fn prompt_context_mode_recalls_the_matching_memory() {
    let repo = Repo::new();
    repo.bury_the_rounding_gotcha();
    repo.ok(&["prompt", "assist", "context"]);
    let context = repo.prompt(ROUNDING_PROMPT);
    assert!(context.contains(ROUNDING), "{context:?}");
}

#[test]
fn mem_search_finds_a_memory_that_shares_only_some_of_the_query_words() {
    let repo = Repo::new();
    let id = repo.remember("gotcha", "Gates must fail closed", "gotcha:fail-closed", &[]);
    let out = repo.ok(&["mem", "search", "gates fail closed zebra"]);
    assert!(out.contains(&id), "{out}");
}

#[test]
fn closing_a_task_records_the_work_and_brings_it_up_later() {
    let repo = Repo::new();
    let started = repo.ok(&["tasks", "start", "Round invoice totals to cents"]);
    let id = started.split_whitespace().find(|t| t.starts_with("T-")).expect("task id").to_owned();
    let summary = "Totals now round half to even";
    let done = repo.ok(&[
        "tasks",
        "done",
        &id,
        summary,
        "--evidence",
        "npm test",
        "--files",
        "src/format.ts",
    ]);
    let key = done
        .lines()
        .find_map(|line| line.strip_prefix("memory: recorded "))
        .unwrap_or_else(|| panic!("no work record: {done}"))
        .trim()
        .to_owned();
    assert!(key.starts_with(&format!("session:task:{id}@")), "local tasks name the author: {key}");
    assert!(done.contains("memory-hint:"), "lessons are still asked for: {done}");
    assert!(repo.session_start().contains(&key), "the next session starts with it");
    let file = repo.root().join("src/format.ts");
    let read = repo.post_tool("Read", json!({ "file_path": file.to_string_lossy() }));
    assert!(read.contains(&format!("{id} done: Round invoice totals to cents")), "{read:?}");
}

// Lookup order: graph -> docs -> grep.

#[test]
fn a_turn_answers_the_first_text_search_with_the_graph_until_the_graph_is_read() {
    let repo = Repo::new();
    repo.session_start();
    repo.prompt(FIND_THE_FORMATTER);
    let grep = repo.pre_tool("Grep", json!({ "pattern": "formatDate", "path": "src" }));
    assert_eq!(decision(&grep), Some("deny"), "{grep}");
    let reason = grep["hookSpecificOutput"]["permissionDecisionReason"].as_str().expect("reason");
    assert!(reason.contains("symbol formatDate  src/format.ts:1"), "{reason}");

    repo.prompt("and where is the money formatted");
    let symbol = repo.pre_tool("mcp__anvil__graph_read_symbol", json!({ "symbol": "formatMoney" }));
    assert_eq!(decision(&symbol), None, "{symbol}");
    let after =
        repo.pre_tool("mcp__anvil__grep", json!({ "pattern": "toFixed", "paths": ["src"] }));
    assert_eq!(decision(&after), None, "grep comes last, once the graph was read: {after}");
}

#[test]
fn direct_searches_are_guarded_and_output_filters_are_not() {
    let repo = Repo::new();
    for (tool, cmd) in [
        ("Bash", "rg -n formatDate src"),
        ("PowerShell", "Select-String -Path src\\*.ts -Pattern formatDate"),
    ] {
        repo.prompt(FIND_THE_FORMATTER);
        let out = repo.pre_tool(tool, json!({ "command": cmd }));
        assert_eq!(decision(&out), Some("deny"), "{cmd}: {out}");
    }
    repo.prompt("run the tests and filter the output");
    let filter = repo.pre_tool("Bash", json!({ "command": "npm test | grep formatDate" }));
    assert_eq!(decision(&filter), None, "{filter}");
}

#[test]
fn searches_fed_by_a_file_list_are_answered_with_the_graph_first() {
    let repo = Repo::new();
    let mut skipped = Vec::new();
    for (tool, cmd) in [
        ("Bash", "find src -name '*.ts' | xargs grep -n formatDate"),
        ("Bash", "git ls-files | xargs rg formatDate"),
        ("Bash", "find src -name '*.ts' -exec grep -n formatDate {} +"),
        ("PowerShell", "Get-ChildItem -Recurse -Filter *.ts | Select-String -Pattern formatDate"),
        ("PowerShell", "gci src -r | sls formatDate"),
    ] {
        repo.prompt(FIND_THE_FORMATTER);
        if decision(&repo.pre_tool(tool, json!({ "command": cmd }))) != Some("deny") {
            skipped.push(cmd);
        }
    }
    assert!(skipped.is_empty(), "these searches skip the graph: {skipped:#?}");
}

#[test]
fn a_harness_notification_keeps_the_lookup_turn() {
    let repo = Repo::new();
    repo.prompt(FIND_THE_FORMATTER);
    let symbol = repo.pre_tool("mcp__anvil__graph_read_symbol", json!({ "symbol": "formatDate" }));
    assert_eq!(decision(&symbol), None, "{symbol}");
    repo.prompt("<task-notification>the build finished</task-notification>");
    let grep = repo.pre_tool("Grep", json!({ "pattern": "formatDate", "path": "src" }));
    assert_eq!(decision(&grep), None, "a notification is not a new user turn: {grep}");
}

// Guards named in CLAUDE.md.

#[test]
fn the_guards_claude_md_names_answer_their_violations() {
    let repo = Repo::new();
    write(repo.root(), "package-lock.json", "{\"lockfileVersion\":3}\n");
    let lockfile = repo.root().join("package-lock.json");
    let read = repo.pre_tool("Read", json!({ "file_path": lockfile.to_string_lossy() }));
    assert_eq!(decision(&read), Some("deny"), "a lockfile is never read whole: {read}");

    let bypass = repo.pre_tool("Bash", json!({ "command": "git commit --no-verify -m wip" }));
    assert_eq!(decision(&bypass), Some("deny"), "{bypass}");

    let build = repo.pre_tool("Bash", json!({ "command": "cargo test" }));
    let wrapped = &build["hookSpecificOutput"]["updatedInput"]["command"];
    assert_eq!(wrapped, "anvil run -- cargo test", "{build}");
}

#[test]
fn a_shell_read_and_a_subagent_read_bring_up_the_memories_linked_to_a_file() {
    let repo = Repo::new();
    let title = "formatDate drops the timezone";
    repo.remember("gotcha", title, "gotcha:format-date-tz", &["--files", "src/format.ts"]);
    let shell = repo.post_tool("Bash", json!({ "command": "cd src && cat format.ts" }));
    assert!(shell.contains(title), "a shell read surfaces the gotcha: {shell:?}");
    let again = repo.post_tool("Bash", json!({ "command": "head -5 src/format.ts" }));
    assert!(!again.contains(title), "once per session and agent: {again:?}");
    let file = repo.root().join("src/format.ts");
    let fields = json!({
        "tool_name": "Read",
        "tool_input": { "file_path": file.to_string_lossy() },
        "tool_response": {},
        "agent_id": "helper",
    });
    let subagent = context(&repo.hook("PostToolUse", fields));
    assert!(subagent.contains(title), "a subagent starts with its own context: {subagent:?}");
}
