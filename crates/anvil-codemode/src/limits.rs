//! The worker's own memory cap: `RLIMIT_AS` on Unix, so an allocation past the cap fails and
//! the worker aborts alone. Windows needs a Job Object for this, which takes `unsafe` FFI the
//! workspace forbids, so there the worker relies on process isolation and the deadline kill.

use anyhow::Result;

/// Caps this process's address space at `max_mb` MiB (`0` leaves it uncapped).
#[cfg(unix)]
pub(crate) fn cap_own_memory(max_mb: u64) -> Result<()> {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    if max_mb == 0 {
        return Ok(());
    }
    let wanted = max_mb.saturating_mul(1024 * 1024);
    let hard = getrlimit(Resource::As).maximum;
    let current = hard.map_or(wanted, |hard| hard.min(wanted));
    setrlimit(Resource::As, Rlimit { current: Some(current), maximum: hard })?;
    Ok(())
}

/// Windows: no cap without a Job Object (see the module docs).
#[cfg(not(unix))]
pub(crate) fn cap_own_memory(_max_mb: u64) -> Result<()> {
    Ok(())
}
