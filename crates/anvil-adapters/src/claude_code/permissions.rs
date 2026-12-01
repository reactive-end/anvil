//! Claude Code's `Bash(...)` permission rules, read from the user's and the project's settings, so
//! a rewrite of a command never changes whether Claude Code allows, asks for, or denies it.

use std::fs;
use std::path::{Path, PathBuf};

use anvil_core::user_config::home_dir;
use serde_json::Value;

/// What Claude Code's rules decide for a shell command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Deny,
    Ask,
    Allow,
    /// No rule matches: the permission mode decides.
    Unmatched,
}

/// The rules of the settings files Claude Code reads for `repo_root`.
#[derive(Debug, Default)]
pub struct BashRules {
    deny: Vec<String>,
    ask: Vec<String>,
    allow: Vec<String>,
}

impl BashRules {
    /// Reads the user's `settings.json` (`~/.claude`), then the project's `.claude/settings.json`
    /// and `.claude/settings.local.json`.
    pub fn load(repo_root: &Path) -> Self {
        // `CLAUDE_CONFIG_DIR` moves the user's settings, as it does for Claude Code itself.
        let user_dir = std::env::var_os("CLAUDE_CONFIG_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|h| h.join(".claude")));
        let mut files: Vec<PathBuf> =
            user_dir.map(|d| d.join("settings.json")).into_iter().collect();
        files.push(repo_root.join(".claude/settings.json"));
        files.push(repo_root.join(".claude/settings.local.json"));
        let mut rules = Self::default();
        for file in files {
            let Some(settings) = fs::read_to_string(&file)
                .ok()
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            else {
                continue;
            };
            for (key, list) in
                [("deny", &mut rules.deny), ("ask", &mut rules.ask), ("allow", &mut rules.allow)]
            {
                let entries =
                    settings.pointer(&format!("/permissions/{key}")).and_then(Value::as_array);
                list.extend(
                    entries
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .filter_map(bash_pattern),
                );
            }
        }
        rules
    }

    /// Builds rules from patterns (the text inside `Bash(...)`); `"*"` stands for a bare `Bash`.
    pub fn from_patterns(deny: &[&str], ask: &[&str], allow: &[&str]) -> Self {
        let own = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect();
        Self { deny: own(deny), ask: own(ask), allow: own(allow) }
    }

    /// Deny wins over ask, and ask over allow, as in Claude Code.
    pub fn decide(&self, command: &str) -> Decision {
        let matches = |list: &[String]| list.iter().any(|p| pattern_matches(p, command.trim()));
        if matches(&self.deny) {
            Decision::Deny
        } else if matches(&self.ask) {
            Decision::Ask
        } else if matches(&self.allow) {
            Decision::Allow
        } else {
            Decision::Unmatched
        }
    }
}

/// The pattern of a `Bash` rule: `Bash` alone is `*`, `Bash(npm test:*)` is `npm test:*`.
fn bash_pattern(rule: &str) -> Option<String> {
    let rule = rule.trim();
    if rule == "Bash" {
        return Some("*".to_owned());
    }
    rule.strip_prefix("Bash(")?.strip_suffix(')').map(str::to_owned)
}

/// `prefix:*` matches the prefix as a whole word; `*` anywhere is a wildcard; anything else must
/// be the exact command.
fn pattern_matches(pattern: &str, command: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix(":*") {
        return command == prefix
            || command.strip_prefix(prefix).is_some_and(|rest| rest.starts_with(' '));
    }
    if !pattern.contains('*') {
        return command == pattern;
    }
    let parts: Vec<&str> = pattern.split('*').collect();
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !command.starts_with(first) || !command[first.len()..].ends_with(last) {
        return false;
    }
    let mut rest = &command[first.len()..command.len() - last.len()];
    for part in &parts[1..parts.len() - 1] {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_follow_claude_code_precedence_and_syntax() {
        let rules = BashRules::from_patterns(
            &["cargo publish:*"],
            &["git push:*"],
            &["npm test", "anvil:*", "npm run *"],
        );
        assert_eq!(rules.decide("cargo publish --dry-run"), Decision::Deny);
        assert_eq!(rules.decide("git push origin main"), Decision::Ask);
        assert_eq!(rules.decide("npm test"), Decision::Allow);
        assert_eq!(rules.decide("npm run build"), Decision::Allow);
        assert_eq!(rules.decide("anvil run -- npm test"), Decision::Allow);
        assert_eq!(rules.decide("npm testx"), Decision::Unmatched);
        assert_eq!(rules.decide("cargo build"), Decision::Unmatched);
        assert_eq!(bash_pattern("Bash"), Some("*".to_owned()));
        assert_eq!(bash_pattern("Read(src/**)"), None);
    }
}
