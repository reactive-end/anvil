//! Destructive-operation rules over expanded shell invocations.

mod code;
mod deletion;
mod disk;
mod listing;
pub mod sql;

use std::path::Path;

use anvil_core::config::security_guard::GuardCategory;

use super::expand::{Invocation, is_inert_text_command};
use super::targets::Site;
use super::{Risk, cloud, git};

/// Describes why `inv`, running in `dir`, is destructive, or `None` when it is routine. `dir` is
/// relative to `root` (empty for `root` itself) or absolute.
pub fn describe(root: &Path, dir: &str, inv: &Invocation) -> Option<Risk> {
    if inv.name.is_empty() {
        let overwrites = disk::describe(inv).map(|d| Risk::catastrophic(GuardCategory::Disk, d));
        return overwrites;
    }
    // Before the inert-text check: `sls` is both Serverless and the PowerShell `Select-String` alias.
    if let Some(risk) = cloud::describe(inv) {
        return Some(risk);
    }
    if let Some(desc) = disk::describe(inv) {
        return Some(Risk::catastrophic(GuardCategory::Disk, desc));
    }
    if is_inert_text_command(&inv.name, &inv.args) {
        return None;
    }
    let site = Site::new(root, dir);
    let local = match inv.name.as_str() {
        "git" => git::describe(&inv.args).map(|d| Risk::new(GuardCategory::Git, d)),
        _ => deletion::describe(&site, inv),
    };
    local
        .or_else(|| inv.code.iter().find_map(|source| code::describe(&site, source)))
        .or_else(|| describe_database(root, inv).map(|d| Risk::new(GuardCategory::Database, d)))
}

/// Describes a .NET method call on the object `object` produced: `(Get-Item ~).Delete($true)`.
pub fn describe_method(
    root: &Path,
    dir: &str,
    object: &Invocation,
    method: &Invocation,
) -> Option<Risk> {
    let deletes = method.name == ".delete";
    deletes.then(|| deletion::describe_method(&Site::new(root, dir), object)).flatten()
}

/// Describes destructive SQL, MongoDB, or Redis text sent to an MCP tool's SQL field; for a
/// database server (`database_tool`) also any write or schema change.
pub fn describe_query(text: &str, database_tool: bool) -> Option<Risk> {
    let write = || match sql::query_access(text) {
        sql::access::Access::Write(what) if database_tool => Some(what),
        _ => None,
    };
    sql::describe_text(text, true).or_else(write).map(|d| Risk::new(GuardCategory::Database, d))
}

fn describe_database(root: &Path, inv: &Invocation) -> Option<&'static str> {
    let has = |word: &str| inv.args.iter().any(|a| a.eq_ignore_ascii_case(word));
    if has("migrate:fresh") || has("db:wipe") {
        return Some("destructive database wipe (`migrate:fresh` / `db:wipe`)");
    }
    if (inv.name == "prisma" || has("prisma")) && has("migrate") && has("reset") {
        return Some("destructive database reset (`prisma migrate reset`)");
    }
    sql::describe_invocation(inv).or_else(|| sql::describe_client_write(root, inv))
}

#[cfg(test)]
mod tests {
    use super::deletion::expand_braces;
    use super::*;
    use crate::shell::expand::expand;

    fn category(cmd: &str) -> Option<GuardCategory> {
        let root = Path::new("/home/ada/repo");
        expand(cmd).invocations.iter().find_map(|inv| describe(root, "", inv)).map(|r| r.category)
    }

    #[test]
    fn database_clients_flag_loose_statements_and_nosql_calls() {
        for cmd in [
            "psql -c \"TRUNCATE users\"",
            "psql -c \"DELETE FROM users\"",
            "psql -c \"DROP INDEX idx_users\"",
            "mysql -e \"ALTER TABLE users DROP COLUMN email\"",
            "mongosh --eval \"db.dropDatabase()\"",
            "mongo app --eval \"db.users.drop()\"",
            "redis-cli FLUSHALL",
            "redis-cli -h cache flushdb",
            "echo 'TRUNCATE users' | psql",
            "psql <<EOF\nDELETE FROM users;\nEOF",
            "docker exec db psql -c \"TRUNCATE users\"",
            "sudo redis-cli flushall",
        ] {
            assert_eq!(category(cmd), Some(GuardCategory::Database), "{cmd}");
        }
    }

    #[test]
    fn database_clients_pass_read_only_statements_and_any_write_asks() {
        assert_eq!(
            category("psql -c \"DELETE FROM users WHERE id = 1\""),
            Some(GuardCategory::Database),
            "a filtered write still changes data"
        );
        for cmd in [
            "psql -c \"SELECT * FROM users\"",
            "redis-cli GET key",
            "mongosh --eval \"db.users.find()\"",
            "truncate -s 0 app.log",
            "cargo test truncate users",
        ] {
            assert_eq!(category(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn categories_follow_the_kind_of_risk() {
        assert_eq!(category("rm -rf /"), Some(GuardCategory::Filesystem));
        assert_eq!(category("find . -delete"), Some(GuardCategory::Filesystem));
        assert_eq!(category("mkfs.ext4 /dev/sda1"), Some(GuardCategory::Disk));
        assert_eq!(category("git reset --hard"), Some(GuardCategory::Git));
        assert_eq!(category("psql -c \"DROP TABLE users\""), Some(GuardCategory::Database));
        assert_eq!(category("sudo aws ec2 terminate-instances"), Some(GuardCategory::Cloud));
        assert_eq!(category("terraform destroy"), Some(GuardCategory::Infra));
        assert_eq!(category("docker system prune"), Some(GuardCategory::Containers));
    }

    #[test]
    fn shell_expansions_do_not_hide_deletion_targets() {
        for cmd in [
            "rm -rf {src,.git}",
            "rm -rf {~,x}",
            "rm -rf a{,/../..}",
            "rm -rf \"$PWD\"",
            "rm -rf \"$(pwd)\"",
            "find . -name '*' -delete",
            "ls | xargs -I{} rm -rf {}",
        ] {
            assert_eq!(category(cmd), Some(GuardCategory::Filesystem), "{cmd}");
        }
        for cmd in ["rm -rf \"$(pwd)/build\"", "find . -name '*.pyc' -delete", "rm -rf ${TMPDIR}x"]
        {
            assert_eq!(category(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn brace_lists_expand_like_the_shell() {
        assert_eq!(expand_braces("{a,b}"), vec!["a", "b"]);
        assert_eq!(expand_braces("x{1,2}y"), vec!["x1y", "x2y"]);
        assert_eq!(expand_braces("{a,{b,c}}"), vec!["a", "b", "c"]);
        assert_eq!(expand_braces("${HOME}"), vec!["${HOME}"]);
        assert_eq!(expand_braces("{}"), vec!["{}"]);
    }
}
