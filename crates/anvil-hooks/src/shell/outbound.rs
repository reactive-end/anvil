//! What leaves the machine: uploads to a host, pushes to a repository nobody configured,
//! publishing, and merging. Once somebody else has a copy nothing brings it back, so those are
//! refused, not run, while nobody is there to ask.

mod hosts;
mod publish;
mod remotes;
mod uploads;

use std::path::Path;

use super::Risk;
use super::expand::Invocation;

pub use uploads::describe_code;

/// Describes what `inv`, running in `dir`, sends out or makes public; `None` for the rest. `dir`
/// is relative to `root` (empty for `root` itself) or absolute, and `all` is the whole command.
pub fn describe(root: &Path, dir: &str, inv: &Invocation, all: &[Invocation]) -> Option<Risk> {
    if inv.name == "git" {
        return remotes::describe(root, dir, &inv.args);
    }
    uploads::describe(inv, all).or_else(|| publish::describe(inv))
}
