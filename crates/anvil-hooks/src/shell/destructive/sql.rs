//! Destructive SQL, MongoDB, and Redis statements in command arguments and database client input.

pub mod access;

use std::path::Path;

use super::super::command_name;
use super::super::expand::{Invocation, own_arguments};
use access::{Access, mongo_access, redis_access, sql_access};

/// Statements dangerous in any command line, because the text rarely appears by accident.
const SQL_PATTERNS: &[(&str, &str)] = &[
    ("drop database", "destructive SQL (`DROP DATABASE`)"),
    ("drop schema", "destructive SQL (`DROP SCHEMA`)"),
    ("drop table", "destructive SQL (`DROP TABLE`)"),
    ("truncate table", "destructive SQL (`TRUNCATE TABLE`)"),
    ("drop index", "destructive SQL (`DROP INDEX`)"),
];
/// Mongo calls matched as raw text inside database clients and MCP database tools.
const NOSQL_PATTERNS: &[(&str, &str)] = &[
    ("dropdatabase(", "dropping a MongoDB database (`dropDatabase()`)"),
    (".drop(", "dropping a MongoDB collection (`.drop()`)"),
];
const REDIS_FLUSH: &[&str] = &["flushall", "flushdb"];
const SQL_CLIENTS: &[&str] = &[
    "psql",
    "mysql",
    "mariadb",
    "sqlite3",
    "sqlcmd",
    "sqlplus",
    "duckdb",
    "mongo",
    "mongosh",
    "redis-cli",
];

/// Words in an MCP server name that mark a database server (`postgres`, `supabase`, `mongodb`, ...).
const DATABASE_SERVER_HINTS: &[&str] = &[
    "postgres",
    "pg",
    "mysql",
    "maria",
    "sqlite",
    "sql",
    "database",
    "db",
    "mongo",
    "redis",
    "supabase",
    "neon",
    "toolbox",
    "duckdb",
    "snowflake",
    "bigquery",
    "clickhouse",
    "cockroach",
    "oracle",
    "mssql",
];
/// Options of the SQL clients whose value is SQL text.
const SQL_TEXT_OPTIONS: &[&str] =
    &["-c", "--command", "-e", "--execute", "-q", "-Q", "--query", "-cmd"];
/// Options whose value is a file of SQL or script to run.
const FILE_OPTIONS: &[&str] = &["-f", "--file", "-i", "--input-file"];
/// Options of `redis-cli` that take a value.
const REDIS_VALUE_OPTIONS: &[&str] = &[
    "-h", "-p", "-a", "-n", "-u", "-s", "-r", "-i", "-d", "--user", "--pass", "--cacert", "--cert",
    "--key", "--sni",
];
/// Largest SQL file read to classify what it does.
const MAX_SQL_FILE_BYTES: u64 = 256 * 1024;

/// The language a database client speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Sql,
    Mongo,
    Redis,
}

/// What a database client invocation runs: its statements and the files it reads them from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientCall {
    pub dialect: Dialect,
    pub texts: Vec<String>,
    pub files: Vec<String>,
}

/// `mcp__<server>__<tool>` of a database MCP server.
pub fn is_database_tool(tool_name: Option<&str>) -> bool {
    let Some(server) = tool_name
        .and_then(|name| name.strip_prefix("mcp__"))
        .and_then(|rest| rest.split_once("__"))
        .map(|(server, _)| server.to_ascii_lowercase())
    else {
        return false;
    };
    server
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| DATABASE_SERVER_HINTS.iter().any(|hint| part.contains(hint)))
}

/// The database client `inv` runs, directly or through a wrapper (`docker exec db psql ...`).
pub fn client_call(inv: &Invocation) -> Option<ClientCall> {
    let (name, args): (String, &[String]) = if SQL_CLIENTS.contains(&inv.name.as_str()) {
        (inv.name.clone(), &inv.args)
    } else {
        let at = inv.args.iter().position(|a| SQL_CLIENTS.contains(&command_name(a).as_str()))?;
        (command_name(&inv.args[at]), &inv.args[at + 1..])
    };
    let dialect = match name.as_str() {
        "mongo" | "mongosh" => Dialect::Mongo,
        "redis-cli" => Dialect::Redis,
        _ => Dialect::Sql,
    };
    let mut call = ClientCall { dialect, texts: Vec::new(), files: inv.inputs.clone() };
    let mut positional = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) if arg.starts_with("--") => (flag, Some(value.to_owned())),
            _ => (arg.as_str(), None),
        };
        let takes_text =
            SQL_TEXT_OPTIONS.contains(&flag) || (dialect == Dialect::Mongo && flag == "--eval");
        let takes_file =
            FILE_OPTIONS.contains(&flag) || (dialect == Dialect::Redis && flag == "--eval");
        let takes_value = takes_text
            || takes_file
            || (dialect == Dialect::Redis && REDIS_VALUE_OPTIONS.contains(&flag));
        if takes_value {
            let value = inline.or_else(|| {
                i += 1;
                args.get(i).cloned()
            });
            if let Some(value) = value {
                if takes_text {
                    call.texts.push(value);
                } else if takes_file {
                    call.files.push(value);
                }
            }
        } else if let Some(script) = arg.strip_prefix('@').filter(|_| name == "sqlplus") {
            call.files.push(script.to_owned());
        } else if !arg.starts_with('-') {
            positional.push(arg.clone());
        }
        i += 1;
    }
    match (dialect, name.as_str()) {
        (Dialect::Redis, _) if !positional.is_empty() => call.texts.push(positional.join(" ")),
        (Dialect::Sql, "sqlite3" | "duckdb") => call.texts.extend(positional.into_iter().skip(1)),
        (Dialect::Mongo, _) => {
            call.files.extend(positional.into_iter().filter(|p| p.ends_with(".js")));
        }
        _ => {}
    }
    call.texts.extend(inv.stdin_text.iter().cloned());
    Some(call)
}

/// What a client invocation does to its database; SQL files inside the repository are read.
pub fn client_access(root: &Path, call: &ClientCall) -> Access {
    let mut texts = call.texts.clone();
    for file in &call.files {
        let path = root.join(file);
        let readable =
            std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX_SQL_FILE_BYTES);
        match readable.then(|| std::fs::read_to_string(&path).ok()).flatten() {
            Some(text) => texts.push(text),
            None => return Access::Write("running a database script Anvil could not read"),
        }
    }
    combine(texts.iter().map(|text| match call.dialect {
        Dialect::Sql => sql_access(text),
        Dialect::Mongo => mongo_access(text),
        Dialect::Redis => {
            redis_access(&text.split_whitespace().map(str::to_owned).collect::<Vec<_>>())
        }
    }))
}

/// The access of database text sent to an MCP tool: SQL, else MongoDB shell text.
pub fn query_access(text: &str) -> Access {
    match sql_access(text) {
        Access::Unknown => mongo_access(text),
        known => known,
    }
}

fn combine(accesses: impl Iterator<Item = Access>) -> Access {
    let mut reads = 0usize;
    let mut unknown = false;
    for access in accesses {
        match access {
            Access::Write(what) => return Access::Write(what),
            Access::Read => reads += 1,
            Access::Unknown => unknown = true,
        }
    }
    if unknown || reads == 0 { Access::Unknown } else { Access::Read }
}

/// A write a database client invocation would make, as the risk text.
pub fn describe_client_write(root: &Path, inv: &Invocation) -> Option<&'static str> {
    match client_access(root, &client_call(inv)?) {
        Access::Write(what) => Some(what),
        _ => None,
    }
}

/// Scans the arguments of `inv`, plus its stdin when it is a database client. What Git is given is
/// a message, a pattern, or a path, never a statement.
pub fn describe_invocation(inv: &Invocation) -> Option<&'static str> {
    if inv.name == "git" {
        return None;
    }
    let in_client = SQL_CLIENTS.contains(&inv.name.as_str());
    let mut text = if in_client { inv.args.join(" ") } else { own_arguments(inv).join(" ") };
    if in_client {
        for stdin in &inv.stdin_text {
            text.push(' ');
            text.push_str(stdin);
        }
    }
    let wraps_client = inv.args.iter().any(|a| SQL_CLIENTS.contains(&command_name(a).as_str()));
    let flushes = matches!(inv.name.as_str(), "flushall" | "flushdb");
    describe_text(&text, in_client || wraps_client || flushes)
}

/// Scans SQL-like text; the broader statements run only where the text is known to reach a database.
pub fn describe_text(text: &str, database_context: bool) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    let sql = lower.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((_, desc)) = SQL_PATTERNS.iter().find(|(pattern, _)| sql.contains(pattern)) {
        return Some(desc);
    }
    if !database_context {
        return None;
    }
    if let Some((_, desc)) = NOSQL_PATTERNS.iter().find(|(pattern, _)| sql.contains(pattern)) {
        return Some(desc);
    }
    describe_loose(&sql)
}

/// Statements that are only unambiguous once the text is known to be database input.
fn describe_loose(sql: &str) -> Option<&'static str> {
    let is_separator = |c: char| c.is_whitespace() || matches!(c, ';' | '(' | ')' | '"' | '\'');
    if sql.split(is_separator).any(|word| REDIS_FLUSH.contains(&word)) {
        return Some("flushing every key of a Redis server (`FLUSHALL` / `FLUSHDB`)");
    }
    sql.split(';').find_map(describe_statement)
}

fn describe_statement(statement: &str) -> Option<&'static str> {
    let words: Vec<&str> = statement.split(|c: char| c.is_whitespace() || c == '"').collect();
    let after = |keyword: &str| words.iter().position(|w| *w == keyword).map(|idx| idx + 1);
    if after("truncate").is_some_and(|next| words.get(next).is_some_and(|w| *w != "table")) {
        return Some("destructive SQL (`TRUNCATE`)");
    }
    let delete_from = words.windows(2).any(|pair| pair == ["delete", "from"]);
    if delete_from && !words.contains(&"where") {
        return Some("destructive SQL (`DELETE FROM` without `WHERE`)");
    }
    let alter = words.windows(2).position(|pair| pair == ["alter", "table"])?;
    words[alter..].contains(&"drop").then_some("destructive SQL (`ALTER TABLE ... DROP`)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_unfiltered_deletes_and_bare_truncates_in_database_context() {
        for sql in [
            "truncate users",
            "TRUNCATE users;",
            "delete from users",
            "DELETE FROM users;",
            "select 1; delete from users",
            "alter table users drop column email",
            "flushall",
            "FLUSHDB",
            "db.dropDatabase()",
            "db.users.drop()",
        ] {
            assert!(describe_text(sql, true).is_some(), "expected a risk for `{sql}`");
        }
        assert!(describe_text("drop index idx_users", false).is_some());
    }

    #[test]
    fn ignores_filtered_deletes_and_statements_outside_database_context() {
        for sql in [
            "delete from users where id = 1",
            "select * from users",
            "alter table users add column x int",
            "create index idx on users(id)",
        ] {
            let found = describe_text(sql, true);
            assert!(found.is_none(), "unexpected risk for `{sql}`: {found:?}");
        }
        assert!(describe_text("delete from users", false).is_none());
        assert!(describe_text("truncate users", false).is_none());
    }
}
