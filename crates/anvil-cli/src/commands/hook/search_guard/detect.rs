//! Classifies a tool call as a code search, a consultation of the graph or docs, or neither.

mod shell;

use std::path::{Path, PathBuf};

use anvil_adapters::contract::NormalizedHookInput;
use serde_json::{Map, Value};

use super::super::payload::{
    extract_command_field, extract_rel_file, is_within_root, strip_tool_namespace,
};
use super::super::shell::expand::string_literals;

const GREP_TOOLS: &[&str] = &["Grep", "grep_search"];
const GLOB_TOOLS: &[&str] = &["Glob", "find_by_name"];
const READ_TOOLS: &[&str] =
    &["Read", "read_file", "view_file", "view_file_outline", "view_code_item"];
const PATTERN_KEYS: &[&str] = &["pattern", "Pattern", "Query", "query"];
const PATH_KEYS: &[&str] = &["path", "SearchPath", "SearchDirectory", "paths"];
const DOCS_DIR: &str = ".harness/docs";

/// What a tool call is for the lookup cascade.
#[derive(Debug, PartialEq, Eq)]
pub enum Call {
    /// A search of the repository's code.
    Search(SearchCall),
    /// A lookup in the graph or docs, with the words it looked up (empty when they are unknown, as
    /// for a whole-repository outline or a concept read, which then cover every search).
    Consult(Vec<String>),
    Other,
}

/// A code search reduced to the words the graph and docs can be asked about.
#[derive(Debug, PartialEq, Eq)]
pub struct SearchCall {
    pub query: String,
    /// Repo-relative folders the search is limited to; empty when it covers the repository.
    pub scope: Vec<String>,
    /// The call does more than look (`git commit ... && grep ...`), so refusing it would lose work
    /// that has nothing to do with the search.
    pub does_more: bool,
}

/// Classifies `input`; anything that cannot be parsed is `Other`.
pub fn classify(root: &Path, input: &NormalizedHookInput) -> Call {
    let Some(name) = input.tool_name.as_deref() else {
        return Call::Other;
    };
    let tool_input = input.tool_input.as_ref();
    if let Some((server, tool)) = mcp_parts(name) {
        return if server.contains("anvil") {
            classify_anvil_mcp(root, tool, tool_input)
        } else {
            Call::Other
        };
    }
    let bare = strip_tool_namespace(Some(name)).unwrap_or_default();
    if GREP_TOOLS.contains(&bare) {
        return tool_search(root, tool_input, query_of_pattern);
    }
    if GLOB_TOOLS.contains(&bare) {
        return tool_search(root, tool_input, query_of_glob);
    }
    if READ_TOOLS.contains(&bare) {
        return read_call(root, tool_input);
    }
    match extract_command_field(tool_input) {
        Some((_, cmd)) => shell::classify(root, cmd),
        None => Call::Other,
    }
}

/// Splits `mcp__<server>__<tool>`.
fn mcp_parts(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix("mcp__")?.rsplit_once("__")
}

fn classify_anvil_mcp(root: &Path, tool: &str, tool_input: Option<&Value>) -> Call {
    match tool {
        "search" | "context_pack" => Call::Consult(input_terms(tool_input)),
        "code_exec" => code_exec_call(root, tool_input),
        _ if tool.starts_with("graph_") => Call::Consult(input_terms(tool_input)),
        "grep" => tool_search(root, tool_input, query_of_pattern),
        _ => Call::Other,
    }
}

/// A Code Mode script consults the graph when it calls `search`, `context_pack`, or a `graph_*`
/// tool; one that only greps is a code search for the words of its string literals.
fn code_exec_call(root: &Path, tool_input: Option<&Value>) -> Call {
    let Some(script) = tool_input.and_then(|v| v.get("script")).and_then(Value::as_str) else {
        return Call::Other;
    };
    let names: Vec<&str> = script
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect();
    if names.iter().any(|w| matches!(*w, "search" | "context_pack") || w.starts_with("graph_")) {
        return Call::Consult(terms_of(&string_literals(script).join(" ")));
    }
    if !names.contains(&"grep") {
        return Call::Other;
    }
    search_call(root, &query_of_pattern(&string_literals(script).join(" ")), &[])
}

/// A read of a concept under `.harness/docs/` consults the docs.
fn read_call(root: &Path, tool_input: Option<&Value>) -> Call {
    match extract_rel_file(root, tool_input) {
        Some(rel) if is_docs_path(&rel) => Call::Consult(Vec::new()),
        _ => Call::Other,
    }
}

/// Builds the call from the pattern and path fields of a search tool.
fn tool_search(root: &Path, tool_input: Option<&Value>, to_query: fn(&str) -> String) -> Call {
    let Some(obj) = tool_input.and_then(Value::as_object) else {
        return Call::Other;
    };
    let Some(pattern) = first_str(obj, PATTERN_KEYS) else {
        return Call::Other;
    };
    search_call(root, &to_query(pattern), &paths_of(obj))
}

/// Shared tail of every detector: the query must be searchable and the search must reach the repo.
pub(super) fn search_call(root: &Path, query: &str, paths: &[String]) -> Call {
    if !is_meaningful_query(query) {
        return Call::Other;
    }
    let inside: Vec<&String> = paths.iter().filter(|p| in_repo(root, p)).collect();
    if !paths.is_empty() && inside.is_empty() {
        return Call::Other;
    }
    // The graph has nothing to say about a lockfile, a log, or a data file: grep is the tool.
    if !inside.is_empty() && inside.iter().all(|p| is_unindexed_file(root, p)) {
        return Call::Other;
    }
    if !inside.is_empty() && inside.iter().all(|p| is_docs_path(p)) {
        return Call::Consult(terms_of(query));
    }
    // Searching files the agent already named is a targeted read, not a hunt through the code.
    if inside.iter().any(|p| is_existing_file(root, p)) {
        return Call::Other;
    }
    if is_prose(query) || is_sweep(query) {
        return Call::Other;
    }
    let mut scope: Vec<String> = inside.iter().map(|p| folder_of(root, p)).collect();
    if scope.iter().any(String::is_empty) {
        scope.clear();
    }
    Call::Search(SearchCall { query: query.to_owned(), scope, does_more: false })
}

/// Two or more exact names in one pattern (`update_order|mark_paid`): the agent knows them and is
/// collecting their uses in one pass, while the graph answers one name at a time.
fn is_sweep(query: &str) -> bool {
    let mut names: Vec<&str> = query
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | ':' | '.')))
        .filter(|word| is_identifier_shaped(word))
        .collect();
    names.sort_unstable();
    names.dedup();
    names.len() >= 2
}

/// The repo-relative folder a searched path or glob starts from (`src/api/*.ts` -> `src/api`);
/// empty for the repository itself and for a path that cannot be placed in it.
fn folder_of(root: &Path, raw: &str) -> String {
    let unified = raw.trim().trim_matches(['"', '\'']).replace('\\', "/");
    let literal = match unified.find(['*', '?', '[', '{', '$', '%']) {
        Some(at) => unified[..at].rfind('/').map_or("", |slash| &unified[..slash]),
        None => unified.as_str(),
    };
    let rel = match Path::new(literal).strip_prefix(root) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) if literal.starts_with('/') || literal.contains([':']) => String::new(),
        Err(_) => literal.to_owned(),
    };
    if rel.split('/').any(|part| part == "..") {
        return String::new();
    }
    rel.split('/').filter(|part| !part.is_empty() && *part != ".").collect::<Vec<_>>().join("/")
}

/// Words of a query worth looking up: three or more letters or digits, lowercase, without shell
/// variables (`$t`, `${name}`) and language keywords (`pub fn`).
pub(super) fn terms_of(query: &str) -> Vec<String> {
    let chars: Vec<char> = query.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !is_word(chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && is_word(chars[i]) {
            i += 1;
        }
        let word: String = chars[start..i].iter().collect::<String>().to_lowercase();
        let before = |n: usize| start.checked_sub(n).and_then(|at| chars.get(at)).copied();
        let variable = before(1) == Some('$') || (before(1) == Some('{') && before(2) == Some('$'));
        if !variable
            && word.chars().count() >= 3
            && !KEYWORDS.contains(&word.as_str())
            && !out.contains(&word)
        {
            out.push(word);
        }
    }
    out
}

/// Terms of every string a tool was called with (`query`, `symbol`, `targets`, ...).
fn input_terms(tool_input: Option<&Value>) -> Vec<String> {
    fn collect(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::String(text) => out.push(text.clone()),
            Value::Array(items) => items.iter().for_each(|v| collect(v, out)),
            Value::Object(map) => map.values().for_each(|v| collect(v, out)),
            _ => {}
        }
    }
    let mut texts = Vec::new();
    if let Some(value) = tool_input {
        collect(value, &mut texts);
    }
    terms_of(&texts.join(" "))
}

/// Sentence-like text (an error message, a log line): three or more words and none shaped like
/// an identifier, so the graph has nothing to answer and grep is the tool.
fn is_prose(query: &str) -> bool {
    let words: Vec<&str> = query.split_whitespace().collect();
    words.len() >= 3 && !words.iter().any(|w| is_identifier_shaped(w))
}

/// `snake_case`, `camelCase`, `a::b`, `obj.method`, or a word with digits.
fn is_identifier_shaped(word: &str) -> bool {
    let trimmed = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
    if trimmed.contains('_')
        || trimmed.contains("::")
        || trimmed.chars().any(|c| c.is_ascii_digit())
    {
        return true;
    }
    if trimmed.split('.').filter(|part| !part.is_empty()).count() > 1 {
        return true;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    chars.windows(2).any(|pair| pair[0].is_lowercase() && pair[1].is_uppercase())
}

/// A path naming an existing file (not a folder) inside the repository.
fn is_existing_file(root: &Path, raw: &str) -> bool {
    // `findstr ... src\a.ts` names a file on every platform the hook runs on.
    let unified = raw.trim().trim_matches(['"', '\'']).replace('\\', "/");
    let cleaned = unified.as_str();
    let path =
        if Path::new(cleaned).is_absolute() { PathBuf::from(cleaned) } else { root.join(cleaned) };
    !cleaned.contains(['*', '?']) && path.is_file()
}

/// Keywords every language repeats: a query made only of these finds nothing in particular.
const KEYWORDS: &[&str] = &[
    "pub",
    "fn",
    "function",
    "def",
    "class",
    "const",
    "let",
    "var",
    "import",
    "export",
    "return",
    "struct",
    "impl",
    "async",
    "await",
    "use",
    "mod",
    "interface",
    "type",
    "from",
    "new",
    "this",
    "self",
    "static",
    "public",
    "private",
    "protected",
    "void",
    "int",
    "string",
    "true",
    "false",
    "null",
    "none",
    "enum",
    "trait",
    "where",
    "match",
    "else",
    "for",
    "while",
    "try",
    "catch",
];

/// A query worth looking up in the graph: it has at least one term (see [`terms_of`]).
fn is_meaningful_query(query: &str) -> bool {
    !terms_of(query).is_empty()
}

/// An existing file the code graph does not index: a lockfile, minified output, or data and text.
fn is_unindexed_file(root: &Path, raw: &str) -> bool {
    let cleaned = raw.trim().trim_matches(['"', '\'']);
    let path =
        if Path::new(cleaned).is_absolute() { PathBuf::from(cleaned) } else { root.join(cleaned) };
    if !path.is_file() {
        return false;
    }
    let name =
        path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let data = [
        "json", "lock", "log", "txt", "csv", "tsv", "xml", "yaml", "yml", "toml", "ini", "env",
        "md",
    ];
    anvil_core::diff_grep::is_noise_file(&name)
        || name.rsplit_once('.').is_some_and(|(_, ext)| data.contains(&ext))
}

fn first_str<'a>(obj: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| obj.get(*k).and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// `path` as a string or `paths` as an array of strings.
fn paths_of(obj: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    for key in PATH_KEYS {
        match obj.get(*key) {
            Some(Value::String(one)) if !one.trim().is_empty() => out.push(one.trim().to_owned()),
            Some(Value::Array(many)) => {
                out.extend(many.iter().filter_map(Value::as_str).map(|s| s.trim().to_owned()));
            }
            _ => {}
        }
    }
    out
}

/// Words of a regex worth asking the graph about: escapes such as `\s` or `\b` are dropped.
fn query_of_pattern(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            chars.next();
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

/// Words of a glob: the stems of its file names (`**/search_guard*.rs` -> `search_guard`).
fn query_of_glob(pattern: &str) -> String {
    let spaced: String = pattern
        .chars()
        .map(|c| {
            if matches!(c, '*' | '?' | '[' | ']' | '{' | '}' | '/' | '\\' | ',' | '!') {
                ' '
            } else {
                c
            }
        })
        .collect();
    spaced
        .split_whitespace()
        .filter_map(|word| word.split('.').next())
        .filter(|stem| stem.chars().count() >= 3)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether the path reaches into the repository (relative paths always do unless they climb out).
pub(super) fn in_repo(root: &Path, raw: &str) -> bool {
    let cleaned = raw.trim().trim_matches(['"', '\'']);
    if cleaned.is_empty() {
        return true;
    }
    if cleaned.starts_with('~') {
        return false;
    }
    // `$f`, `${dir}`, `$env:TEMP`, `%TEMP%`: where they point is unknown here, except the working
    // directory itself.
    if cleaned.starts_with(['$', '%']) {
        return starts_at_working_dir(cleaned);
    }
    let path = Path::new(cleaned);
    let abs: PathBuf = if path.is_absolute() || cleaned.starts_with(['/', '\\']) {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    is_within_root(root, &abs)
}

/// `$PWD`, `${PWD}`, `$(pwd)` or `%CD%`, alone or followed by a path separator.
fn starts_at_working_dir(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    ["${pwd}", "$(pwd)", "$pwd", "%cd%"].iter().any(|var| {
        lower.strip_prefix(var).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '\\']))
    })
}

/// Whether the (repo-relative or absolute) path is inside `.harness/docs/`.
pub(super) fn is_docs_path(raw: &str) -> bool {
    let norm = raw.replace('\\', "/");
    let norm = norm.trim_start_matches("./");
    norm == DOCS_DIR
        || norm.starts_with(".harness/docs/")
        || norm.contains("/.harness/docs/")
        || norm.trim_end_matches('/').ends_with("/.harness/docs")
}
