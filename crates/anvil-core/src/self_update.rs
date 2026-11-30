//! Self update plumbing for `anvil update`: downloading a release archive, checking its digest,
//! and putting its binary in place of the running one.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

/// Largest archive the update accepts.
const MAX_DOWNLOAD: u64 = 256 * 1024 * 1024;

/// File name of the binary inside a release archive.
pub const BIN_NAME: &str = if cfg!(windows) { "anvil.exe" } else { "anvil" };

/// An HTTP agent that names itself and gives up instead of hanging a session.
pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(300))
        .user_agent(concat!("anvil-self-update/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// The body of `url`, capped at [`MAX_DOWNLOAD`].
pub fn fetch(agent: &ureq::Agent, url: &str, accept: &str) -> Result<Vec<u8>> {
    let response = agent
        .get(url)
        .set("Accept", accept)
        .call()
        .with_context(|| format!("failed to download {url}"))?;
    let mut body = Vec::new();
    response
        .into_reader()
        .take(MAX_DOWNLOAD + 1)
        .read_to_end(&mut body)
        .with_context(|| format!("failed to read {url}"))?;
    if body.len() as u64 > MAX_DOWNLOAD {
        bail!("{url} is larger than {MAX_DOWNLOAD} bytes");
    }
    Ok(body)
}

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Fails unless `bytes` hash to `expected`.
pub fn verify(bytes: &[u8], expected: &str) -> Result<()> {
    let actual = sha256_hex(bytes);
    if actual != expected {
        bail!("checksum mismatch: the archive hashes to {actual}, the release says {expected}");
    }
    Ok(())
}

/// Unpacks `archive` (zip or tar.gz, through the system `tar`) into `into` and returns the binary.
pub fn unpack(archive: &Path, into: &Path) -> Result<PathBuf> {
    let output = Command::new("tar")
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(Stdio::null())
        .output()
        .context("failed to run `tar` to unpack the release")?;
    if !output.status.success() {
        bail!("`tar` could not unpack the release: {}", String::from_utf8_lossy(&output.stderr));
    }
    let direct = into.join(BIN_NAME);
    if direct.is_file() {
        return Ok(direct);
    }
    fs::read_dir(into)?
        .flatten()
        .map(|entry| entry.path().join(BIN_NAME))
        .find(|path| path.is_file())
        .with_context(|| format!("the release archive holds no {BIN_NAME}"))
}

/// Puts `new_bin` in place of `exe`. The new binary is staged next to `exe` and must report
/// `expected_version` before the swap; the old one is renamed aside (a running Windows binary can
/// be renamed, not deleted) and removed now or by [`remove_leftovers`] later.
pub fn replace_exe(exe: &Path, new_bin: &Path, expected_version: &str) -> Result<()> {
    let name = exe.file_name().context("the anvil path has no file name")?.to_string_lossy();
    let stage = exe.with_file_name(format!("{name}.new"));
    fs::copy(new_bin, &stage).with_context(|| {
        format!(
            "cannot write next to {} (install anvil in a folder you can write to, or run the \
             update with the rights to change it)",
            exe.display()
        )
    })?;
    make_executable(&stage)?;
    if let Err(err) = check_version(&stage, expected_version) {
        let _ = fs::remove_file(&stage);
        return Err(err);
    }
    let aside = exe.with_file_name(format!("{name}.old-{}", unique_suffix()));
    fs::rename(exe, &aside).with_context(|| format!("cannot move {} aside", exe.display()))?;
    if let Err(err) = fs::rename(&stage, exe) {
        let _ = fs::rename(&aside, exe);
        let _ = fs::remove_file(&stage);
        return Err(err).with_context(|| format!("cannot put the new anvil at {}", exe.display()));
    }
    let _ = fs::remove_file(&aside);
    Ok(())
}

/// Removes binaries an earlier update moved aside, once nothing runs them any more.
pub fn remove_leftovers(exe: &Path) {
    let (Some(dir), Some(name)) = (exe.parent(), exe.file_name()) else {
        return;
    };
    let prefix = format!("{}.old-", name.to_string_lossy());
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn check_version(bin: &Path, expected: &str) -> Result<()> {
    let output = Command::new(bin)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .context("the downloaded anvil does not start")?;
    let text = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || !text.contains(expected) {
        bail!("the downloaded anvil reports `{}`, not {expected}", text.trim());
    }
    Ok(())
}

fn unique_suffix() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .with_context(|| format!("cannot make {} executable", path.display()))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digest_must_match_the_published_checksum() {
        let hash = sha256_hex(b"abc");
        assert_eq!(hash, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(verify(b"abc", &hash).is_ok());
        assert!(verify(b"abd", &hash).is_err());
    }

    #[test]
    fn a_binary_that_does_not_report_the_new_version_is_never_swapped_in() {
        let tmp = tempfile::TempDir::new().unwrap();
        let exe = tmp.path().join(BIN_NAME);
        fs::write(&exe, b"old").unwrap();
        let current = std::env::current_exe().unwrap();
        assert!(replace_exe(&exe, &current, "99.99.99").is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"old", "the installed binary is untouched");
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1, "nothing staged is left");
    }

    #[test]
    fn leftovers_from_an_earlier_update_are_removed() {
        let tmp = tempfile::TempDir::new().unwrap();
        let exe = tmp.path().join(BIN_NAME);
        fs::write(&exe, b"bin").unwrap();
        fs::write(tmp.path().join(format!("{BIN_NAME}.old-1")), b"old").unwrap();
        fs::write(tmp.path().join("other.old-1"), b"keep").unwrap();
        remove_leftovers(&exe);
        let mut left: Vec<_> =
            fs::read_dir(tmp.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, vec![std::ffi::OsString::from(BIN_NAME), "other.old-1".into()]);
    }
}
