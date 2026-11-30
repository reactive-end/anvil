//! Starting `anvil <args>` detached from the hook that asks for it: no console, no inherited
//! pipes, so the hook returns at once and the agent's client never waits on it.

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

/// Runs `exe args...` in the background. `args` are fixed words (`update`, `--background`):
/// they are written into a PowerShell command line on Windows.
pub fn spawn_detached(exe: &Path, args: &[&str]) -> Result<()> {
    if let Some(bad) =
        args.iter().find(|a| !a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
    {
        bail!("`{bad}` is not a plain word");
    }
    spawn(exe, args).with_context(|| format!("failed to start `anvil {}`", args.join(" ")))
}

#[cfg(windows)]
fn spawn(exe: &Path, args: &[&str]) -> Result<()> {
    // Start-Process starts it outside this hook's console and without its pipes.
    let list = args.iter().map(|a| format!("'{a}'")).collect::<Vec<_>>().join(", ");
    let ps_cmd = format!(
        "Start-Process -FilePath $env:ANVIL_BACKGROUND_EXE -ArgumentList @({list}) -WindowStyle \
         Hidden"
    );
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
        .env("ANVIL_BACKGROUND_EXE", exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

#[cfg(not(windows))]
fn spawn(exe: &Path, args: &[&str]) -> Result<()> {
    use std::os::unix::process::CommandExt;
    Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_words_reach_the_command_line() {
        let exe = Path::new("anvil");
        assert!(spawn_detached(exe, &["issue", "send', 'x"]).is_err());
        assert!(spawn_detached(exe, &["$(whoami)"]).is_err());
    }
}
