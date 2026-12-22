//! Unified stdio MCP server exposing `search`, `graph_*`, `grep`, `mem_*`, `task_*`, and `review_*` tools.

pub mod protocol;
pub mod proxy;
pub mod router;
mod schemas;
pub mod search_cascade;
pub mod skills;
pub mod task_memory;
pub mod tasks;
pub mod tools_check;
pub mod tools_codemode;
pub mod tools_graph;
pub mod tools_issue;
pub mod tools_memory;
pub mod tools_review;
pub mod tools_search;
pub mod tools_tasks;
pub mod transport;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use anvil_core::config::AnvilConfig;
use anvil_core::fs_util::{STATE_LOCK_TIMEOUT_MS, with_file_lock};
use anvil_graph::store::GraphHeader;
use anvil_graph::{CodeGraphEngine, store};
use anvil_memory::MemoryEngine;
use anvil_tasks::resolve_author_fast;
use anyhow::Result;

use crate::transport::{JsonRpcRequest, JsonRpcResponse};

/// Shortest time between two comparisons of the graph with the files on disk.
const DISK_CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// Stateful MCP server lazily initializing `anvil-graph` and `anvil-memory`.
pub struct McpServer {
    repo_root: PathBuf,
    config: AnvilConfig,
    graph: Option<CodeGraphEngine>,
    graph_sig: Option<GraphSig>,
    /// When the graph was last compared with the files on disk.
    disk_checked: Option<Instant>,
    memory: Option<MemoryEngine>,
    chunks_sig: Option<DiskSig>,
    global_memory: Option<MemoryEngine>,
    chunks_synced_once: bool,
    initialized: bool,
    /// Tool calls running in the background (tasks extension).
    tasks: tasks::TaskRegistry,
}

impl McpServer {
    /// Creates a new MCP server bound to `repo_root` with fast (< 5ms) lazy engine loading.
    pub fn new(repo_root: impl AsRef<Path>) -> Result<Self> {
        let root = repo_root.as_ref().to_path_buf();
        let config = AnvilConfig::load_or_default(&root)?;
        Ok(Self {
            repo_root: root,
            config,
            graph: None,
            graph_sig: None,
            disk_checked: None,
            memory: None,
            chunks_sig: None,
            global_memory: None,
            chunks_synced_once: false,
            initialized: false,
            tasks: tasks::TaskRegistry::default(),
        })
    }

    /// Project configuration loaded when the server started.
    pub fn config(&self) -> &AnvilConfig {
        &self.config
    }

    /// Returns the repository root path.
    pub fn repo_root(&self) -> &Path {
        &self.repo_root
    }

    /// Returns whether the client completed MCP initialization.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Tool calls running in the background.
    pub fn tasks_mut(&mut self) -> &mut tasks::TaskRegistry {
        &mut self.tasks
    }

    /// Marks the MCP session as initialized.
    pub fn mark_initialized(&mut self) {
        self.initialized = true;
    }

    /// Dispatches a single JSON-RPC 2.0 request/notification.
    pub fn handle_message(&mut self, req: &JsonRpcRequest) -> Option<JsonRpcResponse> {
        router::dispatch(self, req)
    }

    /// Runs the buffered stdio JSON-RPC 2.0 server loop until EOF.
    pub fn run_stdio(&mut self) -> Result<()> {
        transport::run_stdio_loop(|req| self.handle_message(req))
    }

    /// Lazily loads the cached `CodeGraphEngine`, and reloads it when `graph.bin` changed: its
    /// mtime, its size, or the node/edge/file counts in its header. Files edited without the
    /// hooks seeing it (a shell command, `git checkout`, a formatter, codegen) are re-indexed
    /// before the graph answers, at most once every [`DISK_CHECK_INTERVAL`], so a symbol is never
    /// read from lines that moved.
    pub fn ensure_graph(&mut self) -> Result<&mut CodeGraphEngine> {
        let bin_path = store::default_bin_path(&self.repo_root);
        let needs_reload = self.graph.is_none() || graph_sig(&bin_path) != self.graph_sig;

        if needs_reload {
            let engine = CodeGraphEngine::load_cached(&self.repo_root, self.config.clone())?;
            if !bin_path.exists() {
                let _ = engine.save();
            }
            self.graph_sig = graph_sig(&bin_path);
            self.graph = Some(engine);
        }
        if self.disk_checked.is_none_or(|at| at.elapsed() >= DISK_CHECK_INTERVAL) {
            self.disk_checked = Some(Instant::now());
            self.sync_graph_with_disk(&bin_path);
        }

        self.graph.as_mut().ok_or_else(|| anyhow::anyhow!("code graph failed to initialize"))
    }

    /// Re-indexes the files whose size, mtime, and hash no longer match the graph, and saves it.
    fn sync_graph_with_disk(&mut self, bin_path: &Path) {
        let Some(engine) = self.graph.as_mut() else {
            return;
        };
        let Ok(stats) = engine.update_incremental() else {
            return;
        };
        if stats.added + stats.modified + stats.removed == 0 {
            return;
        }
        let lock = self.repo_root.join(".harness/.state/graph.lock");
        if with_file_lock(&lock, STATE_LOCK_TIMEOUT_MS, || engine.save().map(drop)).is_ok() {
            self.graph_sig = graph_sig(bin_path);
        }
    }

    /// Lazily opens `MemoryEngine` and syncs only when the chunk files changed (see [`DiskSig`]).
    pub fn ensure_memory(&mut self) -> Result<&mut MemoryEngine> {
        self.ensure_memory_internal(true)
    }

    /// Lazily opens `MemoryEngine` without scanning chunks (for `mem_save`).
    pub fn ensure_memory_no_sync(&mut self) -> Result<&mut MemoryEngine> {
        self.ensure_memory_internal(false)
    }

    /// The user's global memory, synced with its chunks; `None` until one was ever saved (or
    /// with `create`, opened and created now). Shared by every repository on this machine.
    pub fn global_memory(&mut self, create: bool) -> Result<Option<&mut MemoryEngine>> {
        if self.global_memory.is_none() {
            let author = resolve_author_fast(&self.repo_root).unwrap_or_else(|_| "mcp".to_owned());
            self.global_memory = if create {
                MemoryEngine::open_global(author)?
            } else {
                MemoryEngine::open_global_existing(author)?
            };
            // Read from this repository, the global memory leaves other projects' memories out.
            let config = AnvilConfig::load_or_default(&self.repo_root).unwrap_or_default();
            if let Some(engine) = self.global_memory.as_mut() {
                engine.restrict_to(anvil_core::isolation::Isolation::for_repo(
                    &self.repo_root,
                    &config,
                ));
            }
        } else if let Some(engine) = self.global_memory.as_mut() {
            // Another repository's session may have saved since: pick its chunks up.
            engine.sync()?;
        }
        Ok(self.global_memory.as_mut())
    }

    /// Returns `true` when chunks were already synced and the chunk files match the cache.
    pub fn chunks_cache_is_clean(&self) -> bool {
        self.chunks_synced_once
            && self.chunks_sig.is_some()
            && self.current_chunks_sig() == self.chunks_sig
    }

    /// Records the chunk files after a local `mem_save` without masking the initial sync.
    pub fn refresh_chunks_mtime(&mut self) {
        if self.chunks_synced_once {
            self.chunks_sig = self.current_chunks_sig();
        }
    }

    fn current_chunks_sig(&self) -> Option<DiskSig> {
        dir_sig(&self.repo_root.join(".harness/memory/chunks"))
    }

    fn ensure_memory_internal(&mut self, sync_if_changed: bool) -> Result<&mut MemoryEngine> {
        if self.memory.is_none() {
            let author = resolve_author_fast(&self.repo_root).unwrap_or_else(|_| "mcp".to_owned());
            let engine = MemoryEngine::open_without_sync(&self.repo_root, author)?;
            self.memory = Some(engine);
        }
        let mem = self
            .memory
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("memory engine failed to initialize"))?;

        if sync_if_changed {
            let current = dir_sig(&self.repo_root.join(".harness/memory/chunks"));
            if current.is_some() && (!self.chunks_synced_once || current != self.chunks_sig) {
                mem.sync()?;
                self.chunks_sig = current;
                self.chunks_synced_once = true;
            }
        }
        Ok(mem)
    }
}

/// One version of a file or of a directory's files: the newest mtime, the total size, and the
/// file count. Size and count catch rewrites that land within the clock's granularity (coarse on
/// Linux), and a directory's own mtime misses appends to the files inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DiskSig {
    modified: SystemTime,
    len: u64,
    files: usize,
}

/// `graph.bin`'s file signature plus its header counts, which change with any real rebuild.
type GraphSig = (DiskSig, Option<GraphHeader>);

fn graph_sig(bin_path: &Path) -> Option<GraphSig> {
    let meta = fs::metadata(bin_path).ok()?;
    let disk = DiskSig { modified: meta.modified().ok()?, len: meta.len(), files: 1 };
    Some((disk, store::read_header(bin_path).ok()))
}

fn dir_sig(dir: &Path) -> Option<DiskSig> {
    let mut sig = DiskSig { modified: fs::metadata(dir).ok()?.modified().ok()?, len: 0, files: 0 };
    for meta in fs::read_dir(dir).ok()?.flatten().filter_map(|e| e.metadata().ok()) {
        if !meta.is_file() {
            continue;
        }
        sig.files += 1;
        sig.len += meta.len();
        if let Ok(modified) = meta.modified() {
            sig.modified = sig.modified.max(modified);
        }
    }
    Some(sig)
}

/// Runs the unified `anvil mcp` stdio server for `repo_root`.
pub fn run_stdio_server(repo_root: &Path) -> Result<()> {
    let mut server = McpServer::new(repo_root)?;
    server.run_stdio()
}

/// Runs the Code Mode MCP proxy gateway wrapping external servers from `.harness/mcp-proxy.json`.
pub fn run_proxy_server(repo_root: &Path) -> Result<()> {
    let mut proxy = proxy::ProxyGateway::new(repo_root)?;
    proxy.run_stdio()
}
