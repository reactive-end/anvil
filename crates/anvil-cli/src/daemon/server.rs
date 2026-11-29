//! Resident TCP daemon server holding a hot `CodeGraphEngine` in RAM.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anvil_core::config::AnvilConfig;
use anvil_core::fs_util::atomic_write;
use anvil_graph::{CodeGraphEngine, store};
use anyhow::{Context, Result};
use chrono::Utc;
use ulid::Ulid;

use super::protocol::{
    DaemonEnvelope, DaemonRequest, DaemonResponse, DaemonState as PersistedDaemonState,
};
use super::{read_state, state_path};

const MAX_CONCURRENT_CONNS: usize = 16;
const DEFAULT_IDLE_TIMEOUT_SECS: u64 = 900;
const MAX_DAEMON_REQ_BYTES: usize = 1024 * 1024;

struct DaemonState {
    engine: CodeGraphEngine,
    disk_sig: Option<(SystemTime, u64)>,
}

struct ConnGuard(Arc<AtomicUsize>);

impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Runs the blocking foreground TCP daemon for `repo_root` until `Shutdown` is received.
pub fn run_foreground(repo_root: &Path) -> Result<()> {
    let config = AnvilConfig::load_or_default(repo_root)?;
    let bin_path = store::default_bin_path(repo_root);
    let engine = CodeGraphEngine::load_or_build(repo_root, config)?;
    if !bin_path.is_file() {
        let _ = engine.save();
    }

    let listener = TcpListener::bind("127.0.0.1:0")
        .context("failed to bind local daemon TCP listener on 127.0.0.1:0")?;
    let addr = listener.local_addr().context("failed to read local daemon bound port")?;
    let port = addr.port();
    // A ULID's 80 random bits come from `rand::rng()`, a CSPRNG reseeded from the OS.
    let token = Ulid::new().to_string();
    let pid = std::process::id();

    let persisted =
        PersistedDaemonState { pid, port, token: token.clone(), started_at: Utc::now() };
    let state_bytes = serde_json::to_vec_pretty(&persisted)?;
    atomic_write(&state_path(repo_root), &state_bytes)?;
    restrict_to_owner(&state_path(repo_root));

    let shared_state =
        Arc::new(RwLock::new(DaemonState { engine, disk_sig: disk_file_sig(repo_root) }));
    let shutdown = Arc::new(AtomicBool::new(false));
    let last_activity = Arc::new(AtomicU64::new(epoch_secs()));
    let idle_secs = resolve_idle_timeout_secs();
    if idle_secs > 0 {
        spawn_idle_watchdog(addr, Arc::clone(&shutdown), Arc::clone(&last_activity), idle_secs);
    }
    accept_loop(repo_root, &listener, &token, &shared_state, &shutdown, &last_activity);

    remove_owned_state(repo_root, pid);
    Ok(())
}

/// Blocks in `accept` (no polling). Shutdown and the idle watchdog wake it with a local
/// connection once they set `shutdown`.
fn accept_loop(
    repo_root: &Path,
    listener: &TcpListener,
    token: &str,
    shared_state: &Arc<RwLock<DaemonState>>,
    shutdown: &Arc<AtomicBool>,
    last_activity: &Arc<AtomicU64>,
) {
    let active_conns = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        if shutdown.load(Ordering::Acquire) {
            break;
        }
        match stream {
            Ok(stream) => {
                last_activity.store(epoch_secs(), Ordering::Release);
                spawn_or_handle(stream, token, shared_state, shutdown, &active_conns);
            }
            Err(err) => {
                // Logged, and paced so a persistent failure (out of descriptors) cannot spin.
                anvil_hooks::error_log::log_hook_error(repo_root, "daemon accept", &err);
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// Compares tokens in time independent of where they first differ.
fn tokens_match(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given.bytes().zip(expected.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// `true` for a repository-relative path that stays inside the repository.
fn is_confined_rel_path(rel_path: &str) -> bool {
    let path = Path::new(rel_path);
    !rel_path.is_empty()
        && !path.is_absolute()
        && !rel_path.contains(':')
        && !rel_path.starts_with(['/', '\\'])
        && !rel_path.split(['/', '\\']).any(|part| part == "..")
}

/// Sleeps until the idle deadline (pushed back by every connection), then stops the daemon.
fn spawn_idle_watchdog(
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    last_activity: Arc<AtomicU64>,
    idle_secs: u64,
) {
    std::thread::spawn(move || {
        while !shutdown.load(Ordering::Acquire) {
            let idle_for = epoch_secs().saturating_sub(last_activity.load(Ordering::Acquire));
            if idle_for >= idle_secs {
                shutdown.store(true, Ordering::Release);
                wake_listener(addr);
                return;
            }
            std::thread::sleep(Duration::from_secs(idle_secs - idle_for));
        }
    });
}

/// Unblocks `accept` so the loop sees `shutdown`.
fn wake_listener(addr: SocketAddr) {
    let _ = TcpStream::connect_timeout(&addr, Duration::from_millis(500));
}

/// The state file holds the daemon token: only its owner may read it (Unix; Windows profiles
/// are already private to the user).
fn restrict_to_owner(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn epoch_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn resolve_idle_timeout_secs() -> u64 {
    std::env::var("ANVIL_DAEMON_IDLE_SECS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(DEFAULT_IDLE_TIMEOUT_SECS)
}

fn spawn_or_handle(
    mut stream: TcpStream,
    token: &str,
    shared_state: &Arc<RwLock<DaemonState>>,
    shutdown: &Arc<AtomicBool>,
    active_conns: &Arc<AtomicUsize>,
) {
    if active_conns.load(Ordering::Acquire) < MAX_CONCURRENT_CONNS {
        active_conns.fetch_add(1, Ordering::AcqRel);
        let guard = ConnGuard(Arc::clone(active_conns));
        let expected_token = token.to_owned();
        let state = Arc::clone(shared_state);
        let sd = Arc::clone(shutdown);
        std::thread::spawn(move || {
            let _guard = guard;
            handle_connection(stream, &expected_token, &state, &sd);
        });
    } else {
        let busy = DaemonResponse::Error {
            message: "daemon busy: too many concurrent connections".to_owned(),
        };
        if let Ok(mut payload) = serde_json::to_vec(&busy) {
            payload.push(b'\n');
            let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
            let _ = stream.write_all(&payload);
        }
    }
}

fn handle_connection(
    mut stream: TcpStream,
    expected_token: &str,
    shared_state: &Arc<RwLock<DaemonState>>,
    shutdown: &Arc<AtomicBool>,
) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));

    let mut line = String::new();
    let cloned = match stream.try_clone() {
        Ok(cloned) => cloned,
        Err(_) => return,
    };
    let mut reader = BufReader::new(cloned.take((MAX_DAEMON_REQ_BYTES + 1) as u64));
    if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
        return;
    }
    if line.len() > MAX_DAEMON_REQ_BYTES {
        let err =
            DaemonResponse::Error { message: "daemon request exceeds 1 MiB limit".to_owned() };
        if let Ok(mut payload) = serde_json::to_vec(&err) {
            payload.push(b'\n');
            let _ = stream.write_all(&payload);
        }
        return;
    }

    let response = match serde_json::from_str::<DaemonEnvelope>(&line) {
        Ok(env) if tokens_match(&env.token, expected_token) => {
            dispatch_request(env.request, shared_state, shutdown)
        }
        Ok(_) => DaemonResponse::Error { message: "unauthorized daemon token".to_owned() },
        Err(err) => DaemonResponse::Error { message: format!("invalid request JSON: {err}") },
    };

    if let Ok(mut payload) = serde_json::to_vec(&response) {
        payload.push(b'\n');
        let _ = stream.write_all(&payload);
        let _ = stream.flush();
    }
    if matches!(response, DaemonResponse::ShuttingDown)
        && let Ok(addr) = stream.local_addr()
    {
        wake_listener(addr);
    }
}

fn dispatch_request(
    req: DaemonRequest,
    shared_state: &Arc<RwLock<DaemonState>>,
    shutdown: &Arc<AtomicBool>,
) -> DaemonResponse {
    if matches!(req, DaemonRequest::Shutdown) {
        shutdown.store(true, Ordering::Release);
        return DaemonResponse::ShuttingDown;
    }
    if refresh_if_disk_changed(shared_state).is_err() {
        return poisoned();
    }
    if let DaemonRequest::UpdateFile { rel_path } = req {
        if !is_confined_rel_path(&rel_path) {
            return DaemonResponse::Error {
                message: format!("`{rel_path}` is outside the repository"),
            };
        }
        let Ok(mut state) = shared_state.write() else {
            return poisoned();
        };
        return update_file(&mut state, rel_path);
    }
    // Reads share the lock, so concurrent queries do not wait for each other.
    let Ok(state) = shared_state.read() else {
        return poisoned();
    };
    answer_read(&state.engine, req)
}

fn poisoned() -> DaemonResponse {
    DaemonResponse::Error { message: "daemon engine lock poisoned".to_owned() }
}

fn update_file(state: &mut DaemonState, rel_path: String) -> DaemonResponse {
    match state.engine.update_file(&rel_path) {
        Ok(changed) => {
            if changed && state.engine.save().is_ok() {
                state.disk_sig = disk_file_sig(&state.engine.repo_root);
            }
            DaemonResponse::Updated { rel_path, changed }
        }
        Err(err) => DaemonResponse::Error { message: err.to_string() },
    }
}

fn answer_read(engine: &CodeGraphEngine, req: DaemonRequest) -> DaemonResponse {
    match req {
        DaemonRequest::Ping => DaemonResponse::Pong {
            pid: std::process::id(),
            nodes: engine.graph.nodes.len(),
            edges: engine.graph.edges.len(),
        },
        DaemonRequest::Query { term, limit } => {
            DaemonResponse::QueryHits { hits: engine.query(&term, limit) }
        }
        DaemonRequest::Outline { target, max_tokens } => {
            DaemonResponse::OutlineResult { outline: engine.outline(target.as_deref(), max_tokens) }
        }
        DaemonRequest::ReadSymbol { symbol, include_imports } => {
            match engine.read_symbol(&symbol, include_imports) {
                Ok(slice) => DaemonResponse::SymbolSliceResult { slice },
                Err(err) => DaemonResponse::Error { message: err.to_string() },
            }
        }
        DaemonRequest::BlastRadius { files, depth } => {
            DaemonResponse::BlastResult { report: engine.blast_radius(&files, depth) }
        }
        DaemonRequest::Shutdown | DaemonRequest::UpdateFile { .. } => {
            DaemonResponse::Error { message: "not a read request".to_owned() }
        }
    }
}

fn disk_file_sig(repo_root: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(store::default_bin_path(repo_root)).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Reloads `graph.bin` when another process rewrote it. The check takes the shared lock; only a
/// real change takes the exclusive one, and re-checks since another request may have reloaded.
/// Fails only when the lock is poisoned.
fn refresh_if_disk_changed(shared_state: &Arc<RwLock<DaemonState>>) -> Result<(), ()> {
    let stale = {
        let state = shared_state.read().map_err(|_| ())?;
        let cur = disk_file_sig(&state.engine.repo_root);
        cur.is_some() && cur != state.disk_sig
    };
    if !stale {
        return Ok(());
    }
    let mut state = shared_state.write().map_err(|_| ())?;
    let cur = disk_file_sig(&state.engine.repo_root);
    if cur.is_some()
        && cur != state.disk_sig
        && let Ok(reloaded) =
            CodeGraphEngine::load_cached(&state.engine.repo_root, state.engine.config.clone())
    {
        state.engine = reloaded;
        state.disk_sig = cur;
    }
    Ok(())
}

fn remove_owned_state(repo_root: &Path, pid: u32) {
    if let Some(st) = read_state(repo_root)
        && st.pid == pid
    {
        let _ = fs::remove_file(state_path(repo_root));
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicBool, AtomicU64};
    use std::sync::{Arc, RwLock};
    use std::time::Duration;

    use anvil_core::config::{AnvilConfig, StackKind};
    use anvil_graph::CodeGraphEngine;
    use tempfile::TempDir;

    use super::{
        DaemonState, accept_loop, disk_file_sig, dispatch_request, epoch_secs, spawn_idle_watchdog,
    };
    use crate::daemon::protocol::{DaemonRequest, DaemonResponse};

    #[test]
    fn daemon_reloads_graph_when_rebuilt_externally_on_disk() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/alpha.ts"), "export function alphaOne(): number { return 1; }\n")
            .unwrap();

        let cfg = AnvilConfig { stacks: vec![StackKind::TypeScript], ..AnvilConfig::default() };
        let engine = CodeGraphEngine::build(root, cfg.clone()).unwrap();
        engine.save().unwrap();

        let shared = Arc::new(RwLock::new(DaemonState { engine, disk_sig: disk_file_sig(root) }));
        let shutdown = Arc::new(AtomicBool::new(false));

        // External rebuild adds a brand-new file and saves graph.bin directly to disk.
        fs::write(
            root.join("src/beta.ts"),
            "export function betaFreshSymbol(): number { return 42; }\n",
        )
        .unwrap();
        let rebuilt = CodeGraphEngine::build(root, cfg).unwrap();
        rebuilt.save().unwrap();

        // Dispatching Query should reload graph.bin from disk rather than serving stale RAM.
        let resp = dispatch_request(
            DaemonRequest::Query { term: "betaFreshSymbol".to_owned(), limit: 5 },
            &shared,
            &shutdown,
        );
        match resp {
            DaemonResponse::QueryHits { hits } => {
                assert!(
                    hits.iter().any(|h| h.label.contains("betaFreshSymbol")),
                    "expected externally rebuilt symbol in query hits: {hits:?}"
                );
            }
            other => panic!("unexpected response: {other:?}"),
        }

        // Verify UpdateFile also refreshes disk_sig so stale RAM never overwrites disk.
        fs::write(
            root.join("src/alpha.ts"),
            "export function alphaOne(): number { return 1; }\nexport function alphaTwo(): number { return 2; }\n",
        )
        .unwrap();
        let upd = dispatch_request(
            DaemonRequest::UpdateFile { rel_path: "src/alpha.ts".to_owned() },
            &shared,
            &shutdown,
        );
        assert!(matches!(upd, DaemonResponse::Updated { changed: true, .. }));
        let guard = shared.read().unwrap();
        assert_eq!(guard.disk_sig, disk_file_sig(root));
    }

    #[test]
    fn an_idle_daemon_stops_while_blocked_in_accept() {
        let dir = TempDir::new().unwrap();
        let cfg = AnvilConfig { stacks: vec![StackKind::TypeScript], ..AnvilConfig::default() };
        let engine = CodeGraphEngine::build(dir.path(), cfg).unwrap();
        let shared = Arc::new(RwLock::new(DaemonState { engine, disk_sig: None }));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let shutdown = Arc::new(AtomicBool::new(false));
        let last = Arc::new(AtomicU64::new(epoch_secs()));
        spawn_idle_watchdog(addr, Arc::clone(&shutdown), Arc::clone(&last), 1);
        let (tx, rx) = std::sync::mpsc::channel();
        let root = dir.path().to_path_buf();
        std::thread::spawn(move || {
            accept_loop(&root, &listener, "token", &shared, &shutdown, &last);
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(5)).expect("the idle watchdog wakes and stops accept");
    }

    #[test]
    fn update_requests_stay_inside_the_repository() {
        for ok in ["src/a.ts", "a.rs", "deep/er/x.py"] {
            assert!(super::is_confined_rel_path(ok), "{ok}");
        }
        for bad in ["../x.rs", "src/../../x.rs", "/etc/passwd", "C:/Windows/x.cs", "", r"a/..\..\b"]
        {
            assert!(!super::is_confined_rel_path(bad), "{bad}");
        }
    }

    #[test]
    fn tokens_compare_whole_values() {
        assert!(super::tokens_match("01ABC", "01ABC"));
        assert!(!super::tokens_match("01ABD", "01ABC"));
        assert!(!super::tokens_match("01AB", "01ABC"));
    }
}
