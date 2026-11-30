//! Shell and PowerShell scripts: their functions as symbols, and as edges the scripts they
//! source or run (`source lib.sh`, `bash deploy.sh`, `python tools/x.py`), the folders they run
//! Terraform in (`terraform -chdir=envs/dev`), and calls to their own functions.
//!
//! Edge targets: `script:<path as written>` for a file (resolved from the script's folder, the
//! repository root, or a unique file name), `dir:<path>` for a folder, a bare name for a
//! function of the same file.

use anvil_core::traits::{EdgeKind, EdgeRef, SymbolDef, SymbolKind};

use super::push_edge;

/// File extensions a script may run or source.
const RUNNABLE: &[&str] = &[".sh", ".bash", ".zsh", ".ps1", ".py", ".js", ".ts"];

struct Function {
    name: String,
    start: u32,
    open_depth: usize,
}

/// Symbols and edges of one shell or PowerShell script.
pub fn analyze(file: &str, source: &str) -> (Vec<SymbolDef>, Vec<EdgeRef>) {
    let powershell = file.to_ascii_lowercase().ends_with(".ps1");
    let mut symbols: Vec<SymbolDef> = Vec::new();
    let mut edges: Vec<EdgeRef> = Vec::new();
    let mut depth = 0usize;
    let mut open: Vec<Function> = Vec::new();
    let lines: Vec<(u32, String)> = source
        .lines()
        .enumerate()
        .map(|(i, l)| (i as u32 + 1, strip_comment(l).to_owned()))
        .collect();

    for (line_no, line) in &lines {
        let trimmed = line.trim();
        if let Some(name) = function_header(trimmed, powershell) {
            open.push(Function { name: name.clone(), start: *line_no, open_depth: depth });
            symbols.push(SymbolDef {
                name: name.clone(),
                qualified_name: name,
                kind: SymbolKind::Function,
                file: file.to_owned(),
                line: *line_no,
                end_line: *line_no,
                signature: Some(trimmed.trim_end_matches('{').trim().to_owned()),
                exported: true,
            });
        }
        let owner = open.last().map(|f| f.name.clone());
        for (target, kind) in line_targets(trimmed, file) {
            push_edge(&mut edges, file, owner.clone(), target, kind, *line_no);
        }
        depth = apply_braces(line, depth);
        while let Some(f) = open.last() {
            if depth > f.open_depth || *line_no == f.start && !line.contains('}') {
                break;
            }
            let Some(f) = open.pop() else { break };
            if let Some(sym) = symbols.iter_mut().rev().find(|s| s.name == f.name) {
                sym.end_line = (*line_no).max(f.start);
            }
        }
    }

    function_calls(file, &lines, &symbols, &mut edges);
    (symbols, edges)
}

/// Calls to the script's own functions, from whichever function (or the top level) makes them.
fn function_calls(
    file: &str,
    lines: &[(u32, String)],
    symbols: &[SymbolDef],
    edges: &mut Vec<EdgeRef>,
) {
    let names: Vec<String> = symbols.iter().map(|s| s.name.clone()).collect();
    for (line_no, line) in lines {
        let owner = symbols
            .iter()
            .filter(|s| s.line <= *line_no && *line_no <= s.end_line)
            .max_by_key(|s| s.line)
            .map(|s| s.name.clone());
        for word in command_words(line.trim()) {
            if names.iter().any(|n| n == word) && owner.as_deref() != Some(word) {
                push_edge(edges, file, owner.clone(), word.to_owned(), EdgeKind::Calls, *line_no);
            }
        }
    }
}

/// `name() {`, `function name {`, `function name() {`, PowerShell `function Verb-Noun {`.
fn function_header(line: &str, powershell: bool) -> Option<String> {
    let rest = line.strip_prefix("function ").map(str::trim);
    let candidate = match rest {
        Some(rest) => rest.split(|c: char| c == '(' || c == '{' || c.is_whitespace()).next()?,
        None if !powershell => {
            let (name, after) = line.split_once("()")?;
            if !after.trim_start().starts_with('{') && !after.trim().is_empty() {
                return None;
            }
            name.trim()
        }
        None => return None,
    };
    let valid = !candidate.is_empty()
        && candidate.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ':')
        && !candidate.starts_with(|c: char| c.is_ascii_digit());
    valid.then(|| candidate.to_owned())
}

/// Files and folders a line sources, runs, or points Terraform at.
fn line_targets(line: &str, file: &str) -> Vec<(String, EdgeKind)> {
    let mut out = Vec::new();
    let words: Vec<&str> = line.split_whitespace().collect();
    for (i, raw) in words.iter().enumerate() {
        let word = clean_word(raw);
        let folder = word.strip_prefix("-chdir=").or_else(|| {
            (i > 0 && words[i - 1].trim_start_matches(['(', '"']) == "cd").then_some(word.as_str())
        });
        if let Some(dir) = folder {
            // `cd "$ROOT/envs/dev/$1"` runs in one folder under `envs/dev`: keep the fixed part.
            let dir = fixed_prefix(&strip_variables(dir));
            if !dir.is_empty() && dir != "." && dir != ".." {
                out.push((format!("dir:{dir}"), EdgeKind::Imports));
            }
            continue;
        }
        let sourced =
            i > 0 && matches!(words[i - 1], "source" | ".") && command_start(&words, i - 1);
        let path = strip_variables(&word);
        let lower = path.to_ascii_lowercase();
        if path.is_empty() || !RUNNABLE.iter().any(|ext| lower.ends_with(ext)) {
            continue;
        }
        if file.ends_with(path.trim_start_matches("./")) {
            continue;
        }
        let kind = if sourced { EdgeKind::Imports } else { EdgeKind::Calls };
        out.push((format!("script:{path}"), kind));
    }
    out
}

/// `true` when word `i` starts a command (first word, or after `;`, `&&`, `||`, `|`, `then`, `do`).
fn command_start(words: &[&str], i: usize) -> bool {
    i == 0 || matches!(words[i - 1], ";" | "&&" | "||" | "|" | "then" | "do" | "else" | "&")
}

/// Words in command position on a line (where a function would be called).
fn command_words(line: &str) -> Vec<&str> {
    let words: Vec<&str> = line.split_whitespace().collect();
    words
        .iter()
        .enumerate()
        .filter(|(i, _)| command_start(&words, *i))
        .map(|(_, w)| w.trim_start_matches("$(").trim_end_matches([';', ')']))
        .collect()
}

/// A word without quotes, redirections, and trailing separators.
fn clean_word(raw: &str) -> String {
    raw.trim_matches(|c| matches!(c, '"' | '\'' | '`' | ';' | ')' | '(' | '&' | '|' | '<' | '>'))
        .to_owned()
}

/// `$DIR/../x.sh` gives `../x.sh`: path segments holding variables are dropped from the front.
fn strip_variables(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let segments: Vec<&str> = normalized.split('/').collect();
    let first_plain = segments.iter().position(|s| !s.contains('$') && !s.contains('%'));
    match first_plain {
        Some(0) => normalized,
        Some(start) => segments[start..].join("/"),
        None => String::new(),
    }
}

/// The segments of `path` before the first one holding a variable.
fn fixed_prefix(path: &str) -> String {
    path.split('/')
        .take_while(|s| !s.contains('$') && !s.contains('%'))
        .collect::<Vec<_>>()
        .join("/")
}

/// The line up to an unquoted `#`.
fn strip_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut prev = ' ';
    for (i, c) in line.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '#') if prev.is_whitespace() || i == 0 => return &line[..i],
            _ => {}
        }
        prev = c;
    }
    line
}

/// Brace depth after `line`, counting braces outside quotes and `${...}` expansions.
fn apply_braces(line: &str, mut depth: usize) -> usize {
    let mut quote: Option<char> = None;
    let mut prev = ' ';
    for c in line.chars() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '{') if prev != '$' => depth += 1,
            (None, '}') => depth = depth.saturating_sub(1),
            _ => {}
        }
        prev = c;
    }
    depth
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(edges: &[EdgeRef]) -> Vec<(Option<&str>, &str)> {
        edges
            .iter()
            .map(|e| (e.source_symbol.as_deref(), e.target_path_or_symbol.as_str()))
            .collect()
    }

    #[test]
    fn functions_scripts_and_terraform_folders_are_found() {
        let src = r#"#!/usr/bin/env bash
source "$DIR/lib/comun.sh"   # shared helpers

deploy() {
  terraform -chdir=terraform/envs/dev/llm apply
  bash "$ROOT/code/llm-local/ec2/instalar.sh" --gpu
}

main() {
  deploy
  python tools/check.py
}
main "$@"
"#;
        let (symbols, edges) = analyze("scripts/tf.sh", src);
        let names: Vec<_> = symbols.iter().map(|s| (s.name.as_str(), s.line, s.end_line)).collect();
        assert_eq!(names, [("deploy", 4, 7), ("main", 9, 12)]);
        let found = targets(&edges);
        assert!(found.contains(&(None, "script:lib/comun.sh")), "{found:?}");
        assert!(found.contains(&(Some("deploy"), "dir:terraform/envs/dev/llm")), "{found:?}");
        assert!(
            found.contains(&(Some("deploy"), "script:code/llm-local/ec2/instalar.sh")),
            "{found:?}"
        );
        assert!(found.contains(&(Some("main"), "deploy")), "{found:?}");
        assert!(found.contains(&(Some("main"), "script:tools/check.py")), "{found:?}");
        assert!(found.contains(&(None, "main")), "{found:?}");
        let sourced = edges.iter().find(|e| e.target_path_or_symbol == "script:lib/comun.sh");
        assert_eq!(sourced.map(|e| e.kind), Some(EdgeKind::Imports));
    }

    #[test]
    fn powershell_functions_and_scripts() {
        let src =
            "function Invoke-Deploy {\n  & .\\scripts\\avatar.ps1 -Env dev\n}\nInvoke-Deploy\n";
        let (symbols, edges) = analyze("deploy.ps1", src);
        assert_eq!(symbols[0].name, "Invoke-Deploy");
        assert_eq!(symbols[0].end_line, 3);
        let found = targets(&edges);
        assert!(
            found.contains(&(Some("Invoke-Deploy"), "script:./scripts/avatar.ps1")),
            "{found:?}"
        );
        assert!(found.contains(&(None, "Invoke-Deploy")), "{found:?}");
    }
}
