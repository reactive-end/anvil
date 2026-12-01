//! `log.md` entries, written the way the OKF reference tooling (`okf_log.py`) writes them.

/// Heading of a new `log.md`.
pub const LOG_HEADING: &str = "# Bundle history";

/// Leading bold word of a log entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Initialization,
    Creation,
    Update,
    Verification,
}

impl LogKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Initialization => "Initialization",
            Self::Creation => "Creation",
            Self::Update => "Update",
            Self::Verification => "Verification",
        }
    }
}

/// `* **<kind>**: <message>`.
pub fn log_bullet(kind: LogKind, message: &str) -> String {
    let message = message.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("* **{}**: {message}", kind.as_str())
}

fn date_heading(line: &str) -> Option<&str> {
    let date = line.strip_prefix("##")?;
    if !date.starts_with(char::is_whitespace) {
        return None;
    }
    let date = date.trim();
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    let mut parts = date.split('-');
    let ok = parts.next().is_some_and(|y| digits(y, 4))
        && parts.next().is_some_and(|m| digits(m, 2))
        && parts.next().is_some_and(|d| digits(d, 2))
        && parts.next().is_none();
    ok.then_some(date)
}

/// Records `bullet` under `## <date>`, keeping the log newest first. An entry already listed under
/// that date is not repeated.
pub fn add_log_entry(body: &str, date: &str, bullet: &str) -> String {
    let mut lines: Vec<String> = body.lines().map(str::to_owned).collect();
    let headings: Vec<(usize, String)> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| date_heading(l).map(|d| (i, d.to_owned())))
        .collect();
    if let Some(&(at, _)) = headings.iter().find(|(_, d)| d == date) {
        let end = headings.iter().map(|(i, _)| *i).find(|i| *i > at).unwrap_or(lines.len());
        if lines[at + 1..end].iter().any(|l| l.trim_end() == bullet) {
            return body.to_owned();
        }
        let last = (at + 1..end).rev().find(|i| !lines[*i].trim().is_empty()).unwrap_or(at);
        lines.insert(last + 1, bullet.to_owned());
        return format!("{}\n", lines.join("\n"));
    }
    let block = [format!("## {date}"), String::new(), bullet.to_owned(), String::new()];
    match headings.iter().find(|(_, d)| d.as_str() < date) {
        Some(&(older, _)) => {
            lines.splice(older..older, block);
        }
        None => {
            while lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.pop();
            }
            lines.push(String::new());
            lines.extend(block);
        }
    }
    format!("{}\n", lines.join("\n").trim_end_matches('\n'))
}
