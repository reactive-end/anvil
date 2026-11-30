//! Self update plumbing for `anvil update`: downloading a release archive, checking its digest,
//! and putting its binary in place of the running one.

use std::ffi::OsStr;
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

/// Unpacks `archive` into `into` and returns the binary it holds.
///
/// A `.tar.gz` (Linux and macOS releases) goes through `tar -xzf`, which both systems ship. A
/// `.zip` (Windows releases) never trusts the first `tar` on `PATH`: under Git Bash or MSYS that
/// is GNU tar, which cannot read zip. It tries Windows' own `System32\tar.exe` (bsdtar), then
/// PowerShell's `Expand-Archive`, then `unzip` and `tar` for a zip opened elsewhere.
pub fn unpack(archive: &Path, into: &Path) -> Result<PathBuf> {
    let is_zip = archive.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));
    let attempts = if is_zip {
        zip_unpackers(archive, into)
    } else {
        vec![tar_command("tar".as_ref(), "-xzf", archive, into)]
    };
    let mut failures = Vec::new();
    for mut command in attempts {
        let program = command.get_program().to_string_lossy().into_owned();
        match command.stdin(Stdio::null()).output() {
            // bsdtar exits 0 on some input it cannot read, so success means the binary is there.
            Ok(out) if out.status.success() => match find_binary(into) {
                Ok(bin) => return Ok(bin),
                Err(err) => failures.push(format!("{program}: {err}")),
            },
            Ok(out) => {
                failures.push(format!("{program}: {}", String::from_utf8_lossy(&out.stderr).trim()))
            }
            Err(err) => failures.push(format!("{program}: {err}")),
        }
    }
    bail!("could not unpack {}: {}", archive.display(), failures.join("; "))
}

fn tar_command(program: &OsStr, flags: &str, archive: &Path, into: &Path) -> Command {
    let mut command = Command::new(program);
    command.arg(flags).arg(archive).arg("-C").arg(into);
    command
}

/// The tools that can open a zip, most reliable first.
fn zip_unpackers(archive: &Path, into: &Path) -> Vec<Command> {
    let mut commands = Vec::new();
    if let Some(root) = std::env::var_os("SystemRoot") {
        let tar = PathBuf::from(root).join("System32").join("tar.exe");
        if tar.is_file() {
            commands.push(tar_command(tar.as_os_str(), "-xf", archive, into));
        }
    }
    if cfg!(windows) {
        let mut expand = Command::new("powershell");
        expand
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(
                "Expand-Archive -LiteralPath $env:ANVIL_UNPACK_ARCHIVE                  -DestinationPath $env:ANVIL_UNPACK_DIR -Force",
            )
            .env("ANVIL_UNPACK_ARCHIVE", archive)
            .env("ANVIL_UNPACK_DIR", into);
        commands.push(expand);
    }
    let mut unzip = Command::new("unzip");
    unzip.args(["-o", "-q"]).arg(archive).arg("-d").arg(into);
    commands.push(unzip);
    commands.push(tar_command("tar".as_ref(), "-xf", archive, into));
    commands
}

/// The binary at the top of the unpacked archive, or one folder down.
fn find_binary(into: &Path) -> Result<PathBuf> {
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

    /// A folder holding a fake binary, packed the way the release workflow packs this platform.
    fn release_archive(dir: &Path) -> PathBuf {
        let content = dir.join("content");
        fs::create_dir(&content).unwrap();
        fs::write(content.join(BIN_NAME), b"binary").unwrap();
        if cfg!(windows) {
            let zip = dir.join("anvil.zip");
            let status = Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command"])
                .arg("Compress-Archive -Path $env:SRC -DestinationPath $env:DST")
                .env("SRC", content.join(BIN_NAME))
                .env("DST", &zip)
                .status()
                .unwrap();
            assert!(status.success());
            zip
        } else {
            let tgz = dir.join("anvil.tar.gz");
            let status = Command::new("tar")
                .arg("-C")
                .arg(&content)
                .arg("-czf")
                .arg(&tgz)
                .arg(BIN_NAME)
                .status()
                .unwrap();
            assert!(status.success());
            tgz
        }
    }

    #[test]
    fn this_platforms_release_archive_unpacks_to_its_binary() {
        let tmp = tempfile::TempDir::new().unwrap();
        let archive = release_archive(tmp.path());
        let into = tmp.path().join("unpacked");
        fs::create_dir(&into).unwrap();
        let bin = unpack(&archive, &into).unwrap();
        assert_eq!(bin, into.join(BIN_NAME));
        assert_eq!(fs::read(bin).unwrap(), b"binary");
    }

    #[test]
    fn a_zip_never_relies_on_the_first_tar_on_path() {
        let tmp = tempfile::TempDir::new().unwrap();
        let commands = zip_unpackers(&tmp.path().join("a.zip"), tmp.path());
        let programs: Vec<_> =
            commands.iter().map(|c| c.get_program().to_string_lossy().into_owned()).collect();
        assert_eq!(
            programs.last().map(String::as_str),
            Some("tar"),
            "plain tar is the last resort"
        );
        if cfg!(windows) {
            assert!(
                programs[0].to_ascii_lowercase().ends_with(r"system32\tar.exe"),
                "{programs:?}"
            );
            assert_eq!(programs[1], "powershell");
        }
    }

    #[test]
    fn a_broken_archive_names_every_tool_that_failed() {
        let tmp = tempfile::TempDir::new().unwrap();
        let archive = tmp.path().join("broken.zip");
        fs::write(&archive, b"not a zip").unwrap();
        let err = format!("{:#}", unpack(&archive, tmp.path()).unwrap_err());
        assert!(err.contains("could not unpack") && err.contains("unzip"), "{err}");
    }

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
