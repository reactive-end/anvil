//! What leaves the machine in an issue: no secrets, no absolute paths, no project or
//! organisation names, no e-mail addresses. The issue repository is public.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

/// Longest a single field of a report may be once sanitized.
pub const MAX_FIELD_CHARS: usize = 2000;
/// Longest title.
pub const MAX_TITLE_CHARS: usize = 120;

/// Names that identify where a report came from and must not be published.
#[derive(Debug, Clone, Default)]
pub struct Sanitizer {
    /// Absolute paths replaced by a placeholder (repository root, home), longest first.
    paths: Vec<(String, &'static str)>,
    /// Folder names replaced as whole words (the project, its parent folder).
    names: Vec<(String, &'static str)>,
    /// Removes credentials (the memory redactor, supplied by the caller).
    secrets: Option<fn(&str) -> String>,
}

/// Folder names too generic to identify anything (and that would mangle the text).
const GENERIC_NAMES: &[&str] = &[
    "app",
    "apps",
    "src",
    "code",
    "repo",
    "repos",
    "project",
    "projects",
    "dev",
    "development",
    "work",
    "home",
    "users",
    "user",
    "documents",
    "desktop",
    "git",
    "github",
    "tmp",
    "temp",
];

impl Sanitizer {
    /// Hides `repo_root`, its folder name and its parent's, and the home directory.
    pub fn for_repo(repo_root: Option<&Path>, secrets: Option<fn(&str) -> String>) -> Self {
        let mut out = Self { secrets, ..Self::default() };
        if let Some(root) = repo_root {
            out.add_path(root, "<repo>");
            let mut names = root.components().rev().filter_map(|c| c.as_os_str().to_str());
            if let Some(project) = names.next() {
                out.add_name(project, "<project>");
            }
            if let Some(parent) = names.next() {
                out.add_name(parent, "<org>");
            }
        }
        if let Some(home) = crate::user_config::home_dir() {
            out.add_path(&home, "~");
        }
        out.paths.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
        out
    }

    fn add_path(&mut self, path: &Path, placeholder: &'static str) {
        for variant in path_variants(path) {
            let text = variant.to_string_lossy().replace('\\', "/");
            let text = text.strip_prefix("//?/").unwrap_or(&text).trim_end_matches('/').to_owned();
            if text.len() > 3 && !self.paths.iter().any(|(known, _)| known == &text) {
                self.paths.push((text, placeholder));
            }
        }
    }

    fn add_name(&mut self, name: &str, placeholder: &'static str) {
        let lower = name.to_ascii_lowercase();
        if name.chars().count() >= 4 && !GENERIC_NAMES.contains(&lower.as_str()) {
            self.names.push((name.to_owned(), placeholder));
        }
    }

    /// `text` safe to publish, cut to `max` characters.
    pub fn clean(&self, text: &str, max: usize) -> String {
        let mut out = match self.secrets {
            Some(redact) => redact(text),
            None => text.to_owned(),
        };
        out = out.replace('\\', "/");
        for (path, placeholder) in &self.paths {
            out = replace_ignore_case(&out, path, placeholder);
        }
        out = other_absolute_paths().replace_all(&out, "<path>/$name").into_owned();
        out = emails().replace_all(&out, "<email>").into_owned();
        for (name, placeholder) in &self.names {
            out = replace_word_ignore_case(&out, name, placeholder);
        }
        truncate(out.trim(), max)
    }
}

/// `path` as given and as resolved, with and without macOS's `/private` prefix: a process's
/// working directory comes back resolved (`/private/var/...`) while the text may hold either.
fn path_variants(path: &Path) -> Vec<PathBuf> {
    let mut out = vec![path.to_path_buf()];
    out.extend(path.canonicalize());
    for known in out.clone() {
        if let Ok(rest) = known.strip_prefix("/private") {
            out.push(Path::new("/").join(rest));
        }
    }
    out
}

/// Absolute Windows or Unix paths left after the known ones: only the file name is kept.
fn other_absolute_paths() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?:\b[A-Za-z]:/|/(?:home|Users|root|mnt|opt|var|srv|tmp|private)/)(?:[^\s/'`()<>]+/)*(?P<name>[^\s/'`()<>]+)",
        )
        .expect("valid path regex")
    })
}

fn emails() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").expect("valid email regex")
    })
}

fn replace_ignore_case(text: &str, needle: &str, with: &str) -> String {
    let pattern = format!("(?i){}", regex::escape(needle));
    match Regex::new(&pattern) {
        Ok(re) => re.replace_all(text, with).into_owned(),
        Err(_) => text.to_owned(),
    }
}

fn replace_word_ignore_case(text: &str, word: &str, with: &str) -> String {
    let pattern = format!(r"(?i)\b{}\b", regex::escape(word));
    match Regex::new(&pattern) {
        Ok(re) => re.replace_all(text, with).into_owned(),
        Err(_) => text.to_owned(),
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let cut: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_secrets(text: &str) -> String {
        text.replace("ghp_secret", "[REDACTED]")
    }

    #[test]
    fn project_paths_names_emails_and_secrets_never_leave() {
        let root = Path::new("C:/Development/Fliiper/santander");
        let s = Sanitizer::for_repo(Some(root), Some(fake_secrets));
        let text = "In C:\\Development\\Fliiper\\santander\\vite.config.ts the santander app \
                    (Fliiper) by ana@corp.cl with token ghp_secret and D:/other/place/notes.md";
        let clean = s.clean(text, MAX_FIELD_CHARS);
        for leaked in
            ["santander", "Fliiper", "ana@corp.cl", "ghp_secret", "D:/other", "Development"]
        {
            assert!(!clean.contains(leaked), "{leaked} leaked: {clean}");
        }
        assert!(clean.contains("<repo>/vite.config.ts"), "{clean}");
        assert!(clean.contains("<path>/notes.md"), "{clean}");
        assert!(clean.contains("<project> app (<org>)"), "{clean}");
    }

    #[test]
    fn a_resolved_macos_temp_root_also_hides_the_path_as_written() {
        let s = Sanitizer::for_repo(Some(Path::new("/private/var/folders/ab/T/acme-shop")), None);
        let clean = s.clean("flags /var/folders/ab/T/acme-shop/index.html", MAX_FIELD_CHARS);
        assert_eq!(clean, "flags <repo>/index.html");
    }

    #[test]
    fn generic_folder_names_are_not_replaced_and_long_text_is_cut() {
        let s = Sanitizer::for_repo(Some(Path::new("/srv/code/app")), None);
        assert_eq!(s.clean("the app source code", 100), "the app source code");
        let long = "x".repeat(50);
        assert_eq!(s.clean(&long, 10).chars().count(), 10);
    }
}
