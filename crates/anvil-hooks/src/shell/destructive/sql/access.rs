//! Whether database text only reads or also writes: SQL (with `psql` and `sqlite3` meta commands),
//! MongoDB shell calls, and Redis commands. A write is a `Database` risk the guard asks about; a
//! read is what [`crate::db_reads`] may approve without a prompt.

/// What a piece of database text does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Only reads (every statement known and read-only).
    Read,
    /// Writes or changes something; the text says what.
    Write(&'static str),
    /// Not recognisably database text, or a statement whose effect is unknown.
    Unknown,
}

/// SQL statements that only read, by their first word.
const SQL_READS: &[&str] =
    &["select", "show", "describe", "desc", "explain", "values", "table", "with", "pragma"];
/// Statements that change neither data nor schema (transactions, session settings).
const SQL_NEUTRAL: &[&str] = &[
    "begin",
    "start",
    "commit",
    "rollback",
    "end",
    "abort",
    "savepoint",
    "release",
    "set",
    "reset",
    "use",
    "discard",
    "listen",
    "unlisten",
    "prepare",
    "deallocate",
    "fetch",
    "close",
    "declare",
];
/// SQL statements that write, by their first word, with the risk text.
const SQL_WRITES: &[(&str, &str)] = &[
    ("insert", "writing to a database (`INSERT`)"),
    ("update", "writing to a database (`UPDATE`)"),
    ("delete", "writing to a database (`DELETE`)"),
    ("merge", "writing to a database (`MERGE`)"),
    ("upsert", "writing to a database (`UPSERT`)"),
    ("replace", "writing to a database (`REPLACE`)"),
    ("create", "changing a database schema (`CREATE`)"),
    ("alter", "changing a database schema (`ALTER`)"),
    ("drop", "changing a database schema (`DROP`)"),
    ("truncate", "deleting database rows (`TRUNCATE`)"),
    ("rename", "changing a database schema (`RENAME`)"),
    ("comment", "changing a database schema (`COMMENT`)"),
    ("grant", "changing database permissions (`GRANT`)"),
    ("revoke", "changing database permissions (`REVOKE`)"),
    ("copy", "writing to a database (`COPY`)"),
    ("call", "running a stored procedure (`CALL`)"),
    ("exec", "running a stored procedure (`EXEC`)"),
    ("execute", "running a stored procedure (`EXECUTE`)"),
    ("do", "running database code (`DO`)"),
    ("vacuum", "database maintenance (`VACUUM`)"),
    ("analyze", "database maintenance (`ANALYZE`)"),
    ("reindex", "database maintenance (`REINDEX`)"),
    ("cluster", "database maintenance (`CLUSTER`)"),
    ("refresh", "refreshing a materialized view (`REFRESH`)"),
    ("lock", "locking database tables (`LOCK`)"),
    ("load", "loading data into a database (`LOAD`)"),
    ("import", "loading data into a database (`IMPORT`)"),
    ("attach", "attaching a database (`ATTACH`)"),
    ("detach", "detaching a database (`DETACH`)"),
    ("optimize", "database maintenance (`OPTIMIZE`)"),
    ("flush", "database maintenance (`FLUSH`)"),
    ("kill", "killing a database session (`KILL`)"),
    ("security", "changing database permissions (`SECURITY LABEL`)"),
    ("reassign", "changing database ownership (`REASSIGN`)"),
    ("source", "running a SQL file (`SOURCE`)"),
];
/// Words inside a read-looking statement that make it write (`WITH x AS (DELETE ...)`).
const WRITE_WORDS: &[&str] = &["insert", "update", "delete", "merge"];

/// MongoDB shell methods that write.
const MONGO_WRITES: &[&str] = &[
    ".insert(",
    ".insertone(",
    ".insertmany(",
    ".update(",
    ".updateone(",
    ".updatemany(",
    ".replaceone(",
    ".deleteone(",
    ".deletemany(",
    ".remove(",
    ".findoneandupdate(",
    ".findoneandreplace(",
    ".findoneanddelete(",
    ".findandmodify(",
    ".bulkwrite(",
    ".save(",
    ".createindex(",
    ".createindexes(",
    ".dropindex(",
    ".dropindexes(",
    ".renamecollection(",
    ".createcollection(",
    ".createuser(",
    ".dropuser(",
    ".updateuser(",
    ".grantrolestouser(",
    ".revokerolesfromuser(",
    ".drop(",
    ".dropdatabase(",
    "$out",
    "$merge",
];
/// MongoDB shell methods that only read.
const MONGO_READS: &[&str] = &[
    ".find(",
    ".findone(",
    ".aggregate(",
    ".countdocuments(",
    ".count(",
    ".distinct(",
    ".estimateddocumentcount(",
    ".getcollectionnames(",
    ".getindexes(",
    ".stats(",
    ".explain(",
    "show dbs",
    "show collections",
    "show databases",
    ".getname(",
    ".listcollections(",
];

/// Redis commands that only read.
const REDIS_READS: &[&str] = &[
    "get",
    "mget",
    "getrange",
    "strlen",
    "exists",
    "ttl",
    "pttl",
    "type",
    "keys",
    "scan",
    "hget",
    "hmget",
    "hgetall",
    "hkeys",
    "hvals",
    "hlen",
    "hexists",
    "hscan",
    "llen",
    "lrange",
    "lindex",
    "smembers",
    "scard",
    "sismember",
    "srandmember",
    "sscan",
    "zrange",
    "zrevrange",
    "zrangebyscore",
    "zcard",
    "zscore",
    "zrank",
    "zscan",
    "xrange",
    "xlen",
    "info",
    "dbsize",
    "ping",
    "echo",
    "time",
];
/// Redis commands that write.
const REDIS_WRITES: &[&str] = &[
    "set",
    "setex",
    "psetex",
    "setnx",
    "mset",
    "msetnx",
    "getset",
    "getdel",
    "append",
    "incr",
    "incrby",
    "incrbyfloat",
    "decr",
    "decrby",
    "del",
    "unlink",
    "expire",
    "pexpire",
    "expireat",
    "persist",
    "rename",
    "renamenx",
    "move",
    "hset",
    "hsetnx",
    "hmset",
    "hdel",
    "hincrby",
    "lpush",
    "rpush",
    "lpushx",
    "rpushx",
    "lpop",
    "rpop",
    "lset",
    "lrem",
    "ltrim",
    "linsert",
    "rpoplpush",
    "lmove",
    "sadd",
    "srem",
    "spop",
    "smove",
    "sinterstore",
    "sunionstore",
    "sdiffstore",
    "zadd",
    "zrem",
    "zincrby",
    "zpopmin",
    "zpopmax",
    "zremrangebyscore",
    "zremrangebyrank",
    "xadd",
    "xdel",
    "xtrim",
    "publish",
    "eval",
    "evalsha",
    "fcall",
    "restore",
    "migrate",
    "copy",
    "swapdb",
    "flushall",
    "flushdb",
    "config",
];

/// The access of SQL text: a write when any statement writes, a read when every statement is a
/// known read (transactions and session settings do not count), else unknown.
pub fn sql_access(text: &str) -> Access {
    let mut reads = 0usize;
    let mut unknown = false;
    for statement in statements(&strip_comments(text)) {
        match statement_access(&statement) {
            Some(Access::Write(what)) => return Access::Write(what),
            Some(Access::Read) => reads += 1,
            Some(Access::Unknown) => unknown = true,
            None => {}
        }
    }
    if unknown || reads == 0 { Access::Unknown } else { Access::Read }
}

/// The access of MongoDB shell text.
pub fn mongo_access(text: &str) -> Access {
    let lower = text.to_ascii_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let compact = lower.replace(' ', "");
    if MONGO_WRITES.iter().any(|w| compact.contains(&w.replace(' ', ""))) {
        return Access::Write("writing to a MongoDB database");
    }
    if MONGO_READS.iter().any(|r| lower.contains(r) || compact.contains(&r.replace(' ', ""))) {
        Access::Read
    } else {
        Access::Unknown
    }
}

/// The access of a Redis command given as words (`GET key`).
pub fn redis_access(words: &[String]) -> Access {
    let Some(command) = words.first().map(|w| w.to_ascii_lowercase()) else {
        return Access::Unknown;
    };
    if REDIS_WRITES.contains(&command.as_str()) {
        Access::Write("writing to a Redis database")
    } else if REDIS_READS.contains(&command.as_str()) {
        Access::Read
    } else {
        Access::Unknown
    }
}

/// `None` for an empty or neutral statement.
fn statement_access(statement: &str) -> Option<Access> {
    let trimmed = statement.trim().trim_start_matches('(').trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(meta) = lower.strip_prefix('\\') {
        return Some(psql_meta(meta));
    }
    if let Some(dot) = lower.strip_prefix('.') {
        return Some(sqlite_dot(dot));
    }
    let lower = blank_strings(&lower);
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect();
    let first = *words.first()?;
    if SQL_NEUTRAL.contains(&first) {
        return None;
    }
    if let Some((_, what)) = SQL_WRITES.iter().find(|(word, _)| *word == first) {
        // `COPY ... TO STDOUT` only prints; `COPY ... FROM` loads and `TO '<file>'` writes a file.
        if first == "copy" && words.contains(&"to") && words.contains(&"stdout") {
            return Some(Access::Read);
        }
        return Some(Access::Write(what));
    }
    if SQL_READS.contains(&first) {
        return Some(read_statement(first, &words, &lower));
    }
    Some(Access::Unknown)
}

/// A statement that starts like a read but may still write.
fn read_statement(first: &str, words: &[&str], lower: &str) -> Access {
    let body = &words[1..];
    match first {
        "select" if body.contains(&"into") => {
            Access::Write("writing to a database (`SELECT ... INTO`)")
        }
        "with" | "explain" if body.iter().any(|w| WRITE_WORDS.contains(w)) => {
            Access::Write("writing to a database (a data-modifying statement)")
        }
        "pragma" if lower.contains('=') => Access::Write("changing a database setting (`PRAGMA`)"),
        _ => Access::Read,
    }
}

/// `psql` backslash commands: `\copy ... from` and `\i` write or run unknown SQL; the rest describe.
fn psql_meta(meta: &str) -> Access {
    let name = meta.split_whitespace().next().unwrap_or_default();
    match name {
        "copy" if meta.contains(" from ") => {
            Access::Write("writing to a database (`\\copy ... from`)")
        }
        "i" | "ir" | "include" | "include_relative" => Access::Write("running a SQL file (`\\i`)"),
        "gexec" => Access::Write("running generated SQL (`\\gexec`)"),
        _ => Access::Read,
    }
}

/// `sqlite3` dot commands.
fn sqlite_dot(dot: &str) -> Access {
    let name = dot.split_whitespace().next().unwrap_or_default();
    match name {
        "import" | "restore" | "load" => Access::Write("writing to a SQLite database"),
        "read" => Access::Write("running a SQL file (`.read`)"),
        "shell" | "system" => Access::Unknown,
        _ => Access::Read,
    }
}

/// Replaces the text inside quotes with spaces, so words in string literals are not keywords.
fn blank_strings(text: &str) -> String {
    let mut quote: Option<char> = None;
    text.chars()
        .map(|c| match quote {
            Some(q) if c == q => {
                quote = None;
                c
            }
            Some(_) => ' ',
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                c
            }
            None => c,
        })
        .collect()
}

/// Drops `-- ...` line comments and `/* ... */` block comments outside quotes.
fn strip_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match quote {
            Some(q) => {
                out.push(c);
                if c == q {
                    quote = None;
                }
            }
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                out.push(c);
            }
            None if c == '-' && chars.get(i + 1) == Some(&'-') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                out.push('\n');
            }
            None if c == '/' && chars.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i += 1;
                out.push(' ');
            }
            None => out.push(c),
        }
        i += 1;
    }
    out
}

/// Splits on `;` outside quotes; a line starting with `\` (a `psql` meta command) is its own statement.
fn statements(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for line in text.lines() {
        if quote.is_none() && line.trim_start().starts_with('\\') {
            out.push(std::mem::take(&mut current));
            out.push(line.trim().to_owned());
            continue;
        }
        for c in line.chars() {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '\'' || c == '"' => quote = Some(c),
                None if c == ';' => {
                    out.push(std::mem::take(&mut current));
                    continue;
                }
                None => {}
            }
            current.push(c);
        }
        current.push('\n');
    }
    out.push(current);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_are_reads() {
        for sql in [
            "select * from users limit 5",
            "SELECT count(*) FROM orders WHERE status = 'paid';",
            "with recent as (select * from orders) select * from recent",
            "show tables",
            "describe users",
            "explain select * from users",
            "pragma table_info(users)",
            "\\dt",
            "\\d users",
            ".tables",
            ".schema users",
            "begin; select 1; commit;",
            "select 'insert into x' as text",
            "-- delete from users\nselect 1",
            "copy (select * from users) to stdout",
        ] {
            assert_eq!(sql_access(sql), Access::Read, "{sql}");
        }
    }

    #[test]
    fn writes_and_changes_are_writes() {
        for sql in [
            "insert into users values (1)",
            "UPDATE users SET name = 'x' WHERE id = 1",
            "delete from users where id = 1",
            "select 1; update users set a = 1",
            "create table t (id int)",
            "alter table users add column x int",
            "grant select on users to bob",
            "with gone as (delete from users returning *) select * from gone",
            "explain analyze update users set a = 1",
            "select * into backup from users",
            "pragma journal_mode = wal",
            "copy users from '/tmp/users.csv'",
            "\\copy users from 'users.csv'",
            "\\i migrate.sql",
            ".import users.csv users",
            "call refresh_totals()",
        ] {
            assert!(matches!(sql_access(sql), Access::Write(_)), "{sql}");
        }
    }

    #[test]
    fn text_that_is_not_sql_is_unknown() {
        for text in ["is:open label:bug", "hello world", "", "   "] {
            assert_eq!(sql_access(text), Access::Unknown, "{text}");
        }
    }

    #[test]
    fn mongo_and_redis_are_classified() {
        assert_eq!(mongo_access("db.users.find({ active: true }).limit(5)"), Access::Read);
        assert_eq!(mongo_access("db.orders.aggregate([{ $match: {} }])"), Access::Read);
        assert!(matches!(mongo_access("db.users.insertOne({ a: 1 })"), Access::Write(_)));
        assert!(matches!(mongo_access("db.o.aggregate([{ $out: 'copy' }])"), Access::Write(_)));
        let words = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(redis_access(&words("GET session:1")), Access::Read);
        assert_eq!(redis_access(&words("hgetall user:1")), Access::Read);
        assert!(matches!(redis_access(&words("SET k v")), Access::Write(_)));
        assert!(matches!(redis_access(&words("del k")), Access::Write(_)));
        assert_eq!(redis_access(&words("WHATEVER")), Access::Unknown);
    }
}
