//! Read-only database calls that Anvil approves, so Claude Code runs them without a permission
//! prompt: a shell command made only of database clients whose statements all read (plus filters
//! of their output such as `| head`), or a database MCP server's query tool with read-only SQL or
//! MongoDB text. Writes and schema changes are the security guard's: they ask.

use std::path::Path;

use anvil_adapters::contract::NormalizedHookInput;

use crate::payload::{extract_command_field, strip_tool_namespace};
use crate::security_guard::inputs::{TextKind, guard_texts};
use crate::shell::command_name;
use crate::shell::destructive::sql::access::Access;
use crate::shell::destructive::sql::{client_access, client_call, is_database_tool, query_access};
use crate::shell::expand::{Expansion, expand, expand_posix, expand_powershell};

/// Programs that only reshape the output piped into them.
const OUTPUT_FILTERS: &[&str] = &[
    "head",
    "tail",
    "grep",
    "egrep",
    "fgrep",
    "rg",
    "sort",
    "uniq",
    "wc",
    "cut",
    "column",
    "jq",
    "tr",
    "less",
    "more",
    "cat",
    "select-object",
    "format-table",
    "out-string",
    "select-string",
];

/// The approval note when the whole call only reads a database, else `None`.
pub fn read_only_reason(root: &Path, input: &NormalizedHookInput) -> Option<String> {
    let name = input.tool_name.as_deref();
    if name.is_some_and(|n| n.starts_with("mcp__")) {
        return read_only_query(input).then(|| NOTE.to_owned());
    }
    let (_, cmd) = extract_command_field(input.tool_input.as_ref())?;
    let expansion = match strip_tool_namespace(name).unwrap_or_default() {
        "Bash" => expand_posix(cmd),
        "PowerShell" => expand_powershell(cmd),
        _ => expand(cmd),
    };
    read_only_shell(root, &expansion).then(|| NOTE.to_owned())
}

const NOTE: &str = "Anvil: read-only database query (writes and schema changes still ask).";

fn read_only_query(input: &NormalizedHookInput) -> bool {
    if !is_database_tool(input.tool_name.as_deref()) {
        return false;
    }
    let queries: Vec<&str> = guard_texts(input)
        .into_iter()
        .filter(|t| t.kind == TextKind::Query)
        .map(|t| t.text)
        .collect();
    !queries.is_empty() && queries.iter().all(|q| query_access(q) == Access::Read)
}

fn read_only_shell(root: &Path, expansion: &Expansion) -> bool {
    if !expansion.inline_code.is_empty() || expansion.invocations.is_empty() {
        return false;
    }
    let mut clients = 0usize;
    for inv in &expansion.invocations {
        if inv.depth > 0 || !inv.outputs.iter().all(|out| is_null_device(out)) {
            return false;
        }
        if let Some(call) = client_call(inv) {
            if client_access(root, &call) != Access::Read {
                return false;
            }
            clients += 1;
            continue;
        }
        let filters_output = OUTPUT_FILTERS.contains(&command_name(&inv.name).as_str())
            && inv.piped_from.is_some()
            && inv.inputs.is_empty();
        if !filters_output {
            return false;
        }
    }
    clients > 0
}

fn is_null_device(path: &str) -> bool {
    matches!(path.trim().to_ascii_lowercase().as_str(), "/dev/null" | "nul" | "$null")
}

#[cfg(test)]
mod tests {
    use anvil_adapters::claude_code;
    use anvil_adapters::contract::HookEvent;
    use serde_json::{Value, json};

    use super::*;

    fn call(tool: &str, tool_input: Value) -> NormalizedHookInput {
        let payload = json!({ "session_id": "s", "tool_name": tool, "tool_input": tool_input });
        claude_code::parse_input(&payload.to_string(), Some(HookEvent::PreToolUse)).unwrap()
    }

    fn approved(tool: &str, tool_input: Value) -> bool {
        let dir = tempfile::tempdir().unwrap();
        read_only_reason(dir.path(), &call(tool, tool_input)).is_some()
    }

    fn bash(cmd: &str) -> bool {
        approved("Bash", json!({ "command": cmd }))
    }

    #[test]
    fn commands_that_only_read_a_database_are_approved() {
        for cmd in [
            "psql -h localhost -U app -d shop -c \"select * from users limit 5\"",
            "psql -c '\\dt'",
            "mysql -u root -e \"show tables\"",
            "sqlite3 app.db \"select count(*) from orders\"",
            "sqlite3 app.db .tables",
            "docker exec -i db psql -U app -c \"select 1\"",
            "mongosh shop --eval \"db.users.find().limit(3)\"",
            "redis-cli -h cache GET session:1",
            "psql -c \"select * from orders\" | head -20",
            "PGPASSWORD=x psql -c \"select 1\" 2>/dev/null",
        ] {
            assert!(bash(cmd), "{cmd}");
        }
        assert!(approved("mcp__postgres__query", json!({ "sql": "select * from users" })));
        assert!(approved("mcp__supabase__execute_sql", json!({ "query": "select 1" })));
    }

    #[test]
    fn writes_mixed_commands_and_unknown_text_are_not_approved() {
        for cmd in [
            "psql -c \"update users set a = 1 where id = 2\"",
            "psql -c \"insert into t values (1)\"",
            "mysql -e \"select 1; delete from t where id = 1\"",
            "psql -f migrate.sql",
            "psql < seed.sql",
            "psql",
            "redis-cli SET k v",
            "psql -c \"select 1\" > out.csv",
            "psql -c \"select 1\" && rm -rf build",
            "cat secrets.txt; psql -c \"select 1\"",
            "bash -c 'psql -c \"select 1\"'",
            "npm test",
        ] {
            assert!(!bash(cmd), "{cmd}");
        }
        assert!(!approved(
            "mcp__postgres__query",
            json!({ "sql": "delete from users where id = 1" })
        ));
        assert!(!approved("mcp__github__search_code", json!({ "query": "select" })));
    }
}
