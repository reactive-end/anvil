//! Tells the machine itself and its private network from the rest of the world.

use std::net::Ipv4Addr;

const LOCAL_SUFFIXES: &[&str] =
    &[".localhost", ".local", ".test", ".internal", ".lan", ".home.arpa"];

/// `true` when `target`, a URL or `host[:port][/path]`, names this machine or a private network.
///
/// A host that cannot be read (a variable, a number in disguise) counts as remote.
pub fn is_local(target: &str) -> bool {
    let host = host_of(target);
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified();
    }
    if host == "::1" || LOCAL_SUFFIXES.iter().any(|suffix| host.ends_with(suffix)) {
        return true;
    }
    // One label is a machine or a container of the same network (`localhost`, `api`, `db`).
    // `2130706433` and `0x7f000001` are addresses written to hide, not names.
    let named = host.starts_with(|c: char| c.is_ascii_alphabetic());
    named && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The lowercase host of a URL or of `host[:port][/path]`, past any `user:password@`.
fn host_of(target: &str) -> String {
    let rest = target.split_once("://").map_or(target, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest);
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => host.split(':').next().unwrap_or(host),
    };
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// `true` for a word that reads as a URL.
pub fn is_url(word: &str) -> bool {
    word.contains("://")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_targets_are_the_machine_and_its_private_network() {
        for target in [
            "http://localhost:3000/api",
            "localhost:8080",
            "http://127.0.0.1/x",
            "http://[::1]:3000/",
            "http://192.168.1.20:5000",
            "http://10.0.0.4",
            "http://api:8080/upload",
            "https://shop.test/upload",
            "http://host.docker.internal:9000",
            "http://user:pass@localhost/",
        ] {
            assert!(is_local(target), "{target}");
        }
    }

    #[test]
    fn everything_else_is_remote_disguises_included() {
        for target in [
            "https://example.com/upload",
            "example.com",
            "http://8.8.8.8/",
            "http://localhost@evil.dev/",
            "http://localhost:80@evil.dev/",
            "http://evil.dev/?x=localhost",
            "http://evil.dev\\@localhost/",
            "http://localhost.evil.dev",
            "http://2130706433/",
            "http://0x7f000001/",
            "$API_URL/upload",
            "https://${HOST}/x",
            "",
        ] {
            assert!(!is_local(target), "{target}");
        }
    }
}
