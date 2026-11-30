//! `anvil update`: install the latest GitHub release of Anvil in place of this binary, on request
//! or once a day from a new session (`auto` mode, the default; `notify` only reports it).

mod release;
mod state;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anvil_core::config::self_update::UpdateMode;
use anvil_core::self_update as install;
use anvil_core::user_config::UserConfig;
use anyhow::{Context, Result, bail};

use crate::cli::subcmds::UpdateArgs;
use release::{Release, Version};
use state::{Installed, UpdateState, now_secs};

/// Where the latest release is published.
const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/reactive-end/anvil/releases/latest";
/// Replaces [`LATEST_RELEASE_URL`] (a mirror, or a test server).
const URL_ENV: &str = "ANVIL_UPDATE_URL";
/// Any value turns the automatic check off for this process and what it starts.
const NO_UPDATE_ENV: &str = "ANVIL_NO_UPDATE";

/// Executes `anvil update`.
pub fn execute(args: UpdateArgs) -> Result<()> {
    if let Some(mode) = args.mode {
        let mut cfg = UserConfig::load()?;
        cfg.update.mode = mode.parse()?;
        cfg.save()?;
        println!("automatic updates: {}", cfg.update.mode.as_str());
        return Ok(());
    }
    if args.background {
        return background();
    }
    let current = Version::current();
    let release = latest_release()?;
    let latest = release.version()?;
    let mut state = UpdateState::load();
    state.last_check = now_secs();
    state.latest = Some(latest.to_string());
    state.error = None;
    let _ = state.save();
    if latest <= current {
        println!("anvil {current} is up to date (latest release {latest})");
        return Ok(());
    }
    if args.check {
        println!("anvil {latest} is available (this is {current}); run `anvil update`");
        return Ok(());
    }
    let exe = installed_exe()?;
    install_release(&release, latest, &exe)?;
    println!(
        "anvil updated {current} -> {latest} at {}; sessions, MCP servers and daemons started \
         earlier keep the old version until they restart",
        exe.display()
    );
    Ok(())
}

/// What a new session should hear about updates, and a background check when one is due.
pub fn session_notice() -> Option<String> {
    let exe = installed_exe().ok()?;
    if std::env::var_os(NO_UPDATE_ENV).is_some() || std::env::var_os("CI").is_some() {
        return None;
    }
    install::remove_leftovers(&exe);
    let mode = configured_mode();
    let mut state = UpdateState::load();
    let current = Version::current();
    let mut notice = None;
    if let Some(done) = state.installed.take() {
        notice = Some(format!(
            "Anvil updated itself from {} to {}. Tell the user; MCP servers and daemons started \
             before the update run the old version until the session restarts.",
            done.from, done.to
        ));
        let _ = state.save();
    } else if mode != UpdateMode::Off
        && let Some(latest) = state.latest.as_deref().and_then(|v| Version::parse(v).ok())
        && latest > current
    {
        let why = match (&state.error, mode) {
            (Some(err), UpdateMode::Auto) => format!(" (the automatic install failed: {err})"),
            _ => String::new(),
        };
        notice = Some(format!(
            "Anvil {latest} is available (this is {current}){why}. Tell the user, who can run \
             `anvil update`."
        ));
    }
    let now = now_secs();
    if mode != UpdateMode::Off && state.check_due(now) {
        state.last_check = now;
        if state.save().is_ok() {
            let _ = spawn_background(&exe);
        }
    }
    notice
}

/// `anvil update --background`: the daily check a session starts; installs in `auto` mode.
fn background() -> Result<()> {
    let mode = configured_mode();
    if mode == UpdateMode::Off {
        return Ok(());
    }
    let mut state = UpdateState::load();
    state.last_check = now_secs();
    let current = Version::current();
    let outcome = (|| -> Result<()> {
        let exe = installed_exe()?;
        let release = latest_release()?;
        let latest = release.version()?;
        state.latest = Some(latest.to_string());
        if latest > current && mode == UpdateMode::Auto {
            install_release(&release, latest, &exe)?;
            state.installed = Some(Installed { from: current.to_string(), to: latest.to_string() });
        }
        Ok(())
    })();
    state.error = outcome.err().map(|err| format!("{err:#}"));
    state.save()
}

fn configured_mode() -> UpdateMode {
    UserConfig::load().map(|cfg| cfg.update.mode).unwrap_or_default()
}

fn latest_release() -> Result<Release> {
    let url = std::env::var(URL_ENV).unwrap_or_else(|_| LATEST_RELEASE_URL.to_owned());
    let body = install::fetch(&install::agent(), &url, "application/vnd.github+json")?;
    serde_json::from_slice(&body).context("the release answer is not the JSON GitHub sends")
}

fn install_release(release: &Release, version: Version, exe: &Path) -> Result<()> {
    let target =
        release::current_target().context("no Anvil release is built for this platform")?;
    let (archive, checksum) = release.assets_for(target)?;
    let agent = install::agent();
    let expected = release::parse_checksum(&String::from_utf8_lossy(&install::fetch(
        &agent,
        &checksum.browser_download_url,
        "application/octet-stream",
    )?))?;
    let bytes = install::fetch(&agent, &archive.browser_download_url, "application/octet-stream")?;
    install::verify(&bytes, &expected)?;
    let work = tempfile::TempDir::new().context("cannot create a folder for the download")?;
    let archive_path = work.path().join(&archive.name);
    std::fs::write(&archive_path, &bytes)?;
    let unpacked = work.path().join("unpacked");
    std::fs::create_dir(&unpacked)?;
    let new_bin = install::unpack(&archive_path, &unpacked)?;
    install::replace_exe(exe, &new_bin, &version.to_string())
}

/// This binary, unless it is a development build that cargo owns (`target/debug`, `target/release`).
fn installed_exe() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("cannot find this anvil binary")?;
    // A symlinked install (Homebrew, /usr/local/bin) is updated where the binary really is;
    // Windows paths stay as they are, without the verbatim prefix canonicalize adds.
    #[cfg(unix)]
    let exe = exe.canonicalize().unwrap_or(exe);
    if is_cargo_build(&exe) {
        bail!(
            "{} is a development build; install a release (or `cargo install`) to update it",
            exe.display()
        );
    }
    Ok(exe)
}

fn is_cargo_build(exe: &Path) -> bool {
    let mut dirs = exe.ancestors().skip(1).filter_map(|dir| dir.file_name());
    let in_profile = dirs
        .clone()
        .next()
        .is_some_and(|name| name == "debug" || name == "release" || name == "deps");
    in_profile && dirs.any(|name| name == "target")
}

#[cfg(windows)]
fn spawn_background(exe: &Path) -> Result<()> {
    // Start-Process starts it outside this hook's console and without its pipes.
    let ps_cmd = "Start-Process -FilePath $env:ANVIL_UPDATE_EXE -ArgumentList @('update', \
                  '--background') -WindowStyle Hidden";
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps_cmd])
        .env("ANVIL_UPDATE_EXE", exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("failed to start the background update check")?;
    Ok(())
}

#[cfg(not(windows))]
fn spawn_background(exe: &Path) -> Result<()> {
    use std::os::unix::process::CommandExt;
    Command::new(exe)
        .args(["update", "--background"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .context("failed to start the background update check")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_builds_are_never_replaced() {
        let dev = Path::new("/w/anvil/target/debug/anvil");
        assert!(is_cargo_build(dev));
        assert!(is_cargo_build(Path::new("/w/target/x86_64-pc-windows-msvc/release/anvil.exe")));
        assert!(is_cargo_build(Path::new("/w/target/debug/deps/anvil-1234")));
        assert!(!is_cargo_build(Path::new("/home/u/.cargo/bin/anvil")));
        assert!(!is_cargo_build(Path::new("/usr/local/bin/anvil")));
        assert!(!is_cargo_build(Path::new("/opt/release/anvil")), "no target folder above");
    }
}
