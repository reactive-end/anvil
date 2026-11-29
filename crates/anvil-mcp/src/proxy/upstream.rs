//! Upstream MCP server processes: spawning, JSON-RPC requests with a timeout, and shutdown.

use super::*;

pub(super) struct UpstreamClient {
    pub(super) child: Child,
    pub(super) stdin: BufWriter<ChildStdin>,
    pub(super) rx: Receiver<std::io::Result<Option<String>>>,
    pub(super) next_id: i64,
}

impl Drop for UpstreamClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl UpstreamClient {
    pub(super) fn spawn(root: &Path, spec: &ProxyServerSpec) -> Result<Self> {
        let resolved_bin = resolve_local_or_path_bin(root, &spec.command)
            .unwrap_or_else(|| PathBuf::from(&spec.command));
        let mut cmd = Command::new(&resolved_bin);
        cmd.args(&spec.args)
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        let mut child = cmd
            .spawn()
            .with_context(|| format!("failed to spawn upstream MCP server `{}`", spec.command))?;
        let stdin = BufWriter::new(
            child.stdin.take().ok_or_else(|| anyhow::anyhow!("missing upstream stdin"))?,
        );
        let stdout =
            child.stdout.take().ok_or_else(|| anyhow::anyhow!("missing upstream stdout"))?;
        let rx = spawn_stdout_reader(stdout);
        let mut client = Self { child, stdin, rx, next_id: 1 };
        let _ = client.request(
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "anvil-mcp-proxy", "version": env!("CARGO_PKG_VERSION") }
            }),
        )?;
        client.notify("notifications/initialized", json!({}))?;
        Ok(client)
    }

    pub(super) fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        let line = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        }))?;
        writeln!(self.stdin, "{line}")?;
        self.stdin.flush()?;
        Ok(())
    }

    pub(super) fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let line = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        }))?;
        writeln!(self.stdin, "{line}")?;
        self.stdin.flush()?;

        let deadline = Instant::now() + proxy_request_timeout();
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                bail!("upstream MCP server timed out waiting for `{method}`");
            }
            let raw_line = match self.rx.recv_timeout(remaining) {
                Ok(Ok(Some(line))) => line,
                Ok(Ok(None)) => {
                    bail!("upstream MCP server closed stdout before responding to `{method}`");
                }
                Ok(Err(err)) => return Err(err.into()),
                Err(_) => bail!("upstream MCP server timed out waiting for `{method}`"),
            };
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let val: Value = serde_json::from_str(trimmed)?;
            if val.get("id").and_then(Value::as_i64) == Some(id) {
                if let Some(err) = val.get("error") {
                    bail!("upstream MCP error on `{method}`: {err}");
                }
                return Ok(val.get("result").cloned().unwrap_or(Value::Null));
            }
        }
    }
}

pub(super) fn spawn_stdout_reader(
    stdout: ChildStdout,
) -> Receiver<std::io::Result<Option<String>>> {
    let (tx, rx) = mpsc::sync_channel::<std::io::Result<Option<String>>>(64);
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut buf = String::new();
        loop {
            buf.clear();
            match reader.read_line(&mut buf) {
                Ok(0) => {
                    let _ = tx.send(Ok(None));
                    break;
                }
                Ok(_) => {
                    if tx.send(Ok(Some(buf.clone()))).is_err() {
                        break;
                    }
                }
                Err(err) => {
                    let _ = tx.send(Err(err));
                    break;
                }
            }
        }
    });
    rx
}

pub(super) fn proxy_request_timeout() -> Duration {
    let secs = std::env::var("ANVIL_MCP_PROXY_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&s| s > 0)
        .unwrap_or(30);
    Duration::from_secs(secs)
}
