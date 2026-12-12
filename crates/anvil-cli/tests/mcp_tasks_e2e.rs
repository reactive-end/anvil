//! MCP protocol 2026-07-28 end to end over stdio: a client that declares the tasks extension gets
//! `check` as a background task it polls with `tasks/get`; one that does not gets the finished
//! result in the call itself.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

struct Server {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    _home: TempDir,
}

impl Server {
    fn start(root: &std::path::Path) -> Self {
        let home = TempDir::new().expect("home");
        let mut child = Command::new(env!("CARGO_BIN_EXE_anvil"))
            .args(["--root"])
            .arg(root)
            .arg("mcp")
            .current_dir(root)
            .env("ANVIL_HOME", home.path())
            .env("ANVIL_NO_AUTO_DAEMON", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn anvil mcp");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        Self { child, stdin, stdout, _home: home }
    }

    fn call(&mut self, id: i64, method: &str, params: Value, tasks: bool) -> Value {
        let mut caps = json!({});
        if tasks {
            caps["extensions"] = json!({ "io.modelcontextprotocol/tasks": {} });
        }
        let mut params = params;
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": caps
        });
        let req = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        writeln!(self.stdin, "{req}").expect("write");
        self.stdin.flush().expect("flush");
        let mut line = String::new();
        self.stdout.read_line(&mut line).expect("read");
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("response JSON: {line}"))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn repo() -> TempDir {
    let dir = TempDir::new().expect("repo");
    let git = Command::new("git").args(["init", "-q"]).current_dir(dir.path()).output();
    assert!(git.expect("git").status.success());
    let init = Command::new(env!("CARGO_BIN_EXE_anvil"))
        .args(["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"])
        .current_dir(dir.path())
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .output()
        .expect("init");
    assert!(init.status.success(), "{}", String::from_utf8_lossy(&init.stderr));
    std::fs::write(dir.path().join("notes.md"), "# Notes\n").expect("write");
    dir
}

#[test]
fn check_runs_as_a_task_the_client_polls_until_it_completes() {
    let repo = repo();
    let mut server = Server::start(repo.path());
    let created =
        server.call(1, "tools/call", json!({ "name": "check", "arguments": { "tier": 0 } }), true);
    let task = &created["result"];
    assert_eq!(task["resultType"], "task", "{created}");
    assert_eq!(task["status"], "working");
    assert!(task["pollIntervalMs"].as_u64().is_some() && task["createdAt"].is_string());
    let id = task["taskId"].as_str().expect("taskId").to_owned();

    let deadline = Instant::now() + Duration::from_secs(120);
    let done = loop {
        let got = server.call(2, "tasks/get", json!({ "taskId": id }), true);
        let status = got["result"]["status"].as_str().unwrap_or("").to_owned();
        if status != "working" {
            break got;
        }
        assert!(Instant::now() < deadline, "task never finished");
        std::thread::sleep(Duration::from_millis(200));
    };
    let result = &done["result"];
    assert_eq!(result["status"], "completed", "{done}");
    assert_eq!(result["resultType"], "complete");
    let text = result["result"]["content"][0]["text"].as_str().expect("text");
    assert!(text.contains("anvil check"), "{text}");
    assert!(result["result"]["structuredContent"]["passed"].is_boolean());

    let unknown = server.call(3, "tasks/cancel", json!({ "taskId": "nope" }), true);
    assert_eq!(unknown["error"]["code"], -32602);
    let cancelled_done = server.call(4, "tasks/cancel", json!({ "taskId": id }), true);
    assert_eq!(cancelled_done["result"]["resultType"], "complete");
}

#[test]
fn without_the_tasks_extension_check_answers_with_the_finished_result() {
    let repo = repo();
    let mut server = Server::start(repo.path());
    let resp =
        server.call(1, "tools/call", json!({ "name": "check", "arguments": { "tier": 0 } }), false);
    let result = &resp["result"];
    assert_eq!(result["resultType"], "complete", "{resp}");
    assert!(result["content"][0]["text"].as_str().unwrap_or("").contains("anvil check"));

    let bad =
        server.call(2, "tools/call", json!({ "name": "check", "arguments": { "tier": 7 } }), false);
    assert_eq!(bad["result"]["isError"], true, "{bad}");
}
