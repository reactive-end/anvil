//! What a GitHub release offers this machine: its version, the archive built for this target, and
//! the checksum published next to it.

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// A `major.minor.patch` version; pre-release suffixes are not published as latest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    /// Parses `0.8.1` or `v0.8.1`.
    pub fn parse(text: &str) -> Result<Self> {
        let core = text.trim().trim_start_matches('v');
        let core = core.split(['-', '+']).next().unwrap_or(core);
        let parts = core
            .split('.')
            .map(|part| part.parse::<u64>().with_context(|| format!("bad version `{text}`")))
            .collect::<Result<Vec<_>>>()?;
        match parts.as_slice() {
            [major, minor, patch] => Ok(Self(*major, *minor, *patch)),
            _ => bail!("bad version `{text}`"),
        }
    }

    /// The version of this binary.
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self(0, 0, 0))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// One downloadable file of a release.
#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

/// The fields of `GET /repos/{owner}/{repo}/releases/latest` that the update needs.
#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn version(&self) -> Result<Version> {
        Version::parse(&self.tag_name)
    }

    /// The archive built for `target` and its `.sha256` file.
    pub fn assets_for(&self, target: &str) -> Result<(&Asset, &Asset)> {
        let name = archive_name(&self.tag_name, target);
        let find = |wanted: &str| self.assets.iter().find(|asset| asset.name == wanted);
        let archive = find(&name)
            .with_context(|| format!("release {} has no archive for {target}", self.tag_name))?;
        let checksum = find(&format!("{name}.sha256"))
            .with_context(|| format!("release {} has no checksum for {name}", self.tag_name))?;
        Ok((archive, checksum))
    }
}

/// The Rust target this binary was built for, as the release archives name it.
pub fn current_target() -> Option<&'static str> {
    let arch = if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        return None;
    };
    let target = match (arch, std::env::consts::OS) {
        ("x86_64", "windows") => "x86_64-pc-windows-msvc",
        ("aarch64", "windows") => "aarch64-pc-windows-msvc",
        ("x86_64", "macos") => "x86_64-apple-darwin",
        ("aarch64", "macos") => "aarch64-apple-darwin",
        ("x86_64", "linux") if cfg!(target_env = "musl") => "x86_64-unknown-linux-musl",
        ("x86_64", "linux") => "x86_64-unknown-linux-gnu",
        ("aarch64", "linux") => "aarch64-unknown-linux-gnu",
        _ => return None,
    };
    Some(target)
}

/// `anvil-v0.8.1-x86_64-pc-windows-msvc.zip`, as the release workflow packages it.
pub fn archive_name(tag: &str, target: &str) -> String {
    let ext = if target.contains("windows") { "zip" } else { "tar.gz" };
    format!("anvil-{tag}-{target}.{ext}")
}

/// The hex digest from a `.sha256` file (`<hash>  <file name>`).
pub fn parse_checksum(text: &str) -> Result<String> {
    let hash = text.trim_start_matches('\u{feff}').split_whitespace().next().unwrap_or_default();
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("the checksum file does not start with a SHA-256 digest");
    }
    Ok(hash.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically_with_or_without_the_tag_prefix() {
        assert!(Version::parse("v0.10.0").unwrap() > Version::parse("0.9.9").unwrap());
        assert_eq!(Version::parse("v1.2.3-rc1").unwrap(), Version(1, 2, 3));
        assert!(Version::parse("1.2").is_err());
        assert!(Version::parse("one.two.three").is_err());
        assert_eq!(Version(0, 8, 1).to_string(), "0.8.1");
    }

    #[test]
    fn the_release_offers_the_archive_and_checksum_of_this_target() {
        let json = r#"{"tag_name":"v0.9.0","assets":[
            {"name":"anvil-v0.9.0-x86_64-pc-windows-msvc.zip","browser_download_url":"https://x/a.zip"},
            {"name":"anvil-v0.9.0-x86_64-pc-windows-msvc.zip.sha256","browser_download_url":"https://x/a.sha"},
            {"name":"anvil-v0.9.0-x86_64-apple-darwin.tar.gz","browser_download_url":"https://x/m.tgz"}
        ]}"#;
        let release: Release = serde_json::from_str(json).unwrap();
        assert_eq!(release.version().unwrap(), Version(0, 9, 0));
        let (archive, checksum) = release.assets_for("x86_64-pc-windows-msvc").unwrap();
        assert_eq!(archive.browser_download_url, "https://x/a.zip");
        assert_eq!(checksum.browser_download_url, "https://x/a.sha");
        assert!(release.assets_for("x86_64-apple-darwin").is_err(), "no checksum published");
        assert!(release.assets_for("aarch64-unknown-linux-gnu").is_err());
    }

    #[test]
    fn archives_are_zip_on_windows_and_tar_gz_elsewhere() {
        assert_eq!(
            archive_name("v0.8.1", "aarch64-pc-windows-msvc"),
            "anvil-v0.8.1-aarch64-pc-windows-msvc.zip"
        );
        assert_eq!(
            archive_name("v0.8.1", "x86_64-unknown-linux-musl"),
            "anvil-v0.8.1-x86_64-unknown-linux-musl.tar.gz"
        );
        assert!(current_target().is_some(), "this machine has a published build");
    }

    #[test]
    fn a_checksum_file_yields_its_digest() {
        let hash = "AB".repeat(32);
        assert_eq!(parse_checksum(&format!("{hash}  anvil.zip\r\n")).unwrap(), "ab".repeat(32));
        assert!(parse_checksum("not a hash  anvil.zip").is_err());
        assert!(parse_checksum("").is_err());
    }
}
