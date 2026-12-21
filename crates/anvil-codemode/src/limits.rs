//! The worker's own memory cap. Linux has `RLIMIT_AS`: an allocation past the cap fails and the
//! worker aborts alone. Windows needs a Job Object for that, which takes `unsafe` FFI the workspace
//! forbids, and macOS accepts the limit without enforcing it; there a watchdog thread reads the
//! worker's memory and ends the worker when it passes the cap.

use anyhow::Result;

/// What the watchdog writes to stderr before it ends the worker.
#[cfg(not(target_os = "linux"))]
const OVER_CAP: &str = "Code Mode memory cap passed";

const MIB: u64 = 1024 * 1024;

/// Whether a dead worker's `stderr` says it went past its memory cap.
pub(crate) fn died_of_memory(stderr: &str) -> bool {
    #[cfg(not(target_os = "linux"))]
    if stderr.contains(OVER_CAP) {
        return true;
    }
    stderr.contains("memory allocation of")
}

/// Caps this process's address space at `max_mb` MiB (`0` leaves it uncapped).
#[cfg(target_os = "linux")]
pub(crate) fn cap_own_memory(max_mb: u64) -> Result<()> {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    if max_mb == 0 {
        return Ok(());
    }
    let wanted = max_mb.saturating_mul(MIB);
    let hard = getrlimit(Resource::As).maximum;
    let current = hard.map_or(wanted, |hard| hard.min(wanted));
    setrlimit(Resource::As, Rlimit { current: Some(current), maximum: hard })?;
    Ok(())
}

/// Starts the thread that ends this process once it uses more than `max_mb` MiB (`0`: none).
#[cfg(not(target_os = "linux"))]
pub(crate) fn cap_own_memory(max_mb: u64) -> Result<()> {
    use anyhow::Context;
    /// A reading walks the system's process list, a few milliseconds on Windows.
    const POLL: std::time::Duration = std::time::Duration::from_millis(20);
    if max_mb == 0 {
        return Ok(());
    }
    let mut meter = Meter::new().context("this system does not report the process's memory")?;
    let cap = max_mb.saturating_mul(MIB);
    let watch = move || {
        loop {
            if meter.used_bytes().is_some_and(|used| used > cap) {
                eprintln!("{OVER_CAP}: {max_mb} MiB");
                std::process::exit(3);
            }
            std::thread::sleep(POLL);
        }
    };
    std::thread::Builder::new().name("memory-cap".to_owned()).spawn(watch)?;
    Ok(())
}

/// Reads what this process holds.
#[cfg(not(target_os = "linux"))]
struct Meter {
    system: sysinfo::System,
    pid: sysinfo::Pid,
}

#[cfg(not(target_os = "linux"))]
impl Meter {
    fn new() -> Option<Self> {
        let pid = sysinfo::get_current_pid().ok()?;
        let mut meter = Self { system: sysinfo::System::new(), pid };
        meter.used_bytes().map(|_| meter)
    }

    /// The commit charge on Windows, which counts a block as soon as it is allocated; the resident
    /// memory elsewhere, where the virtual size includes untouched mappings.
    fn used_bytes(&mut self) -> Option<u64> {
        let only_memory = sysinfo::ProcessRefreshKind::nothing().with_memory();
        let own = sysinfo::ProcessesToUpdate::Some(&[self.pid]);
        self.system.refresh_processes_specifics(own, false, only_memory);
        let process = self.system.process(self.pid)?;
        Some(if cfg!(windows) { process.virtual_memory() } else { process.memory() })
    }
}
