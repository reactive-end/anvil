//! Checks a memory's source quotes against the files: a quote whose text is gone means the code
//! the memory describes changed (or the memory never matched it), so the memory reads as stale.

use std::path::Path;

use crate::model::SourceQuote;

/// Why the quotes no longer hold, or `None` when every quoted text is still in its file.
pub fn broken_quote(project_root: &Path, quotes: &[SourceQuote]) -> Option<String> {
    for quote in quotes {
        let path = project_root.join(&quote.file);
        let Ok(content) = std::fs::read_to_string(&path) else {
            return Some(format!("quoted file `{}` is gone", quote.file));
        };
        if !squash(&content).contains(&squash(&quote.text)) {
            let mut shown: String = quote.text.chars().take(80).collect();
            if quote.text.chars().count() > 80 {
                shown.push('…');
            }
            return Some(format!("quoted text is no longer in `{}`: \"{shown}\"", quote.file));
        }
    }
    None
}

/// Collapses whitespace runs to one space, so re-indented or re-wrapped code still matches.
fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quote(file: &str, text: &str) -> SourceQuote {
        SourceQuote { file: file.to_owned(), text: text.to_owned() }
    }

    #[test]
    fn a_quote_holds_until_its_text_or_file_is_gone() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(
            dir.path().join("a.rs"),
            "fn add(a: i32,\n       b: i32) -> i32 { a + b }\n",
        )
        .expect("write");
        assert_eq!(broken_quote(dir.path(), &[quote("a.rs", "fn add(a: i32, b: i32)")]), None);
        let changed = broken_quote(dir.path(), &[quote("a.rs", "fn sub(")]).expect("broken");
        assert!(changed.contains("no longer in `a.rs`"), "{changed}");
        let gone = broken_quote(dir.path(), &[quote("b.rs", "x")]).expect("gone");
        assert!(gone.contains("`b.rs` is gone"), "{gone}");
    }
}
