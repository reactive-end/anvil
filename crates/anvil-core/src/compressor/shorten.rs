//! Shortens long tool output for the model: the first lines, the lines that report an error and
//! the last lines, with the full text kept in `.harness/.state/logs/` for a bounded read.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::Result;
use regex::Regex;

use super::{strip_ansi, truncate_line_utf8, write_raw_log};

/// Bytes of one kept line; longer lines are clipped.
const MAX_LINE_BYTES: usize = 400;

/// Output shortened for the model, and where the full text went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortenedOutput {
    pub text: String,
    /// The full output, under `.harness/.state/logs/`.
    pub log: PathBuf,
    pub omitted_lines: usize,
}

/// Shortens `text` when it has more than `max_lines` lines or `max_chars` characters; `None` when
/// it fits (or `max_lines` is 0). The full text is written to a log first, so nothing is lost.
pub fn shorten_long_output(
    repo_root: &Path,
    text: &str,
    max_lines: usize,
    max_chars: usize,
) -> Result<Option<ShortenedOutput>> {
    if max_lines == 0 {
        return Ok(None);
    }
    let line_count = text.lines().count();
    if line_count <= max_lines && text.chars().count() <= max_chars {
        return Ok(None);
    }
    let log = write_raw_log(repo_root, text)?;
    let cleaned = strip_ansi(text);
    let lines: Vec<&str> = cleaned.lines().collect();
    let head = (max_lines / 5).clamp(5, 60).min(lines.len());
    let tail = (max_lines * 2 / 5).clamp(10, 120).min(lines.len().saturating_sub(head));
    let middle = &lines[head..lines.len() - tail];
    let flagged: Vec<&str> =
        middle.iter().copied().filter(|line| reports_problem(line)).take(max_lines / 5).collect();

    let rel = log.strip_prefix(repo_root).unwrap_or(&log).to_string_lossy().replace('\\', "/");
    let omitted = middle.len().saturating_sub(flagged.len());
    let mut out: Vec<String> = Vec::with_capacity(head + flagged.len() + tail + 3);
    out.extend(lines[..head].iter().map(|line| truncate_line_utf8(line, MAX_LINE_BYTES)));
    out.push(format!(
        "[anvil: {omitted} of {} lines left out{}; the full output is in `{rel}` (read a line range of it)]",
        lines.len(),
        if flagged.is_empty() { String::new() } else { format!(", {} error lines kept below", flagged.len()) }
    ));
    out.extend(flagged.iter().map(|line| truncate_line_utf8(line, MAX_LINE_BYTES)));
    if !flagged.is_empty() {
        out.push("[anvil: last lines]".to_owned());
    }
    out.extend(lines[lines.len() - tail..].iter().map(|l| truncate_line_utf8(l, MAX_LINE_BYTES)));
    let mut shortened = out.join("\n");
    if text.ends_with('\n') {
        shortened.push('\n');
    }
    Ok(Some(ShortenedOutput { text: shortened, log, omitted_lines: omitted }))
}

/// `true` for a line that reports an error, a failure or a panic.
fn reports_problem(line: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\b(error|errors|failed|failure|fatal|panic(ked)?|exception|traceback)\b|^\s*E\s{2,}")
            .expect("problem regex")
    })
    .is_match(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_output_is_left_alone() {
        let dir = tempfile::tempdir().expect("tmp");
        let text = "ok\n".repeat(10);
        assert!(shorten_long_output(dir.path(), &text, 300, 60_000).expect("run").is_none());
        assert!(shorten_long_output(dir.path(), &"x\n".repeat(900), 0, 10).expect("off").is_none());
    }

    #[test]
    fn long_output_keeps_head_errors_and_tail_and_logs_everything() {
        let dir = tempfile::tempdir().expect("tmp");
        let mut text = String::new();
        for i in 0..1000 {
            if i == 500 {
                text.push_str("error[E0308]: mismatched types in src/lib.rs\n");
            } else {
                text.push_str(&format!("line {i}\n"));
            }
        }
        let short = shorten_long_output(dir.path(), &text, 100, 20_000).expect("run").expect("cut");
        assert!(short.text.starts_with("line 0\n"));
        assert!(short.text.contains("error[E0308]"), "the error line is kept");
        assert!(short.text.trim_end().ends_with("line 999"));
        assert!(short.text.contains(".harness/.state/logs/"), "names the log");
        assert!(short.text.lines().count() < 100, "{}", short.text.lines().count());
        assert_eq!(std::fs::read_to_string(&short.log).expect("log"), text, "nothing is lost");
        assert!(short.omitted_lines > 800);
    }

    #[test]
    fn a_few_huge_lines_count_by_characters() {
        let dir = tempfile::tempdir().expect("tmp");
        let text = format!("{}\n", "y".repeat(100_000));
        let short = shorten_long_output(dir.path(), &text, 300, 60_000).expect("run").expect("cut");
        assert!(short.text.len() < 2_000, "{}", short.text.len());
    }
}
