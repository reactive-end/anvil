//! The Markdown of a filed issue and of the comment a repeated defect adds to it.

use super::QueuedIssue;

/// Title of the GitHub issue: `[auto] false positive in root-hygiene: <title>`.
pub fn issue_title(issue: &QueuedIssue) -> String {
    format!("[auto] {} in {}: {}", issue.kind.label(), issue.component, issue.title)
}

/// Body of a new issue. The report id is written in plain text so a search finds it.
pub fn render_body(issue: &QueuedIssue) -> String {
    let mut out = String::new();
    section(&mut out, "What happened", &issue.what_happened);
    section(&mut out, "Expected", &issue.expected);
    if !issue.steps.is_empty() {
        out.push_str("### Steps to reproduce\n\n");
        for (n, step) in issue.steps.iter().enumerate() {
            out.push_str(&format!("{}. {step}\n", n + 1));
        }
        out.push('\n');
    }
    if let Some(evidence) = &issue.evidence {
        out.push_str(&format!(
            "### Evidence\n\n```text\n{}\n```\n\n",
            evidence.replace("```", "'''")
        ));
    }
    out.push_str("### Environment\n\n");
    out.push_str(&format!("- Anvil: {}\n- OS: {}\n", issue.anvil_version, issue.os));
    if !issue.stacks.is_empty() {
        out.push_str(&format!("- Project stacks: {}\n", issue.stacks.join(", ")));
    }
    out.push_str(&format!(
        "- Component: `{}`\n- Kind: {}\n- Seen: {} time(s)\n- Report id: `{}`\n\n",
        issue.component,
        issue.kind.label(),
        issue.occurrences,
        issue.fingerprint
    ));
    out.push_str(
        "<sub>Filed automatically by Anvil from an agent's report, on behalf of the signed-in \
         GitHub user. Project names, paths, e-mail addresses and secrets were removed before \
         filing; it still needs a human to confirm it is real and reproducible.</sub>\n",
    );
    out
}

/// Comment added when a defect already filed shows up again.
pub fn render_repeat_comment(issue: &QueuedIssue) -> String {
    let mut out = format!(
        "Seen again on Anvil {} ({}), {} more time(s).\n\n",
        issue.anvil_version, issue.os, issue.occurrences
    );
    section(&mut out, "What happened this time", &issue.what_happened);
    out.push_str(&format!("Report id: `{}`\n", issue.fingerprint));
    out
}

fn section(out: &mut String, heading: &str, text: &str) {
    if !text.trim().is_empty() {
        out.push_str(&format!("### {heading}\n\n{}\n\n", text.trim()));
    }
}
