//! Brief replies for the agent: the rules once per session (and again after a fresh context), one
//! reminder line on each later prompt, and one notice when the person turns them off.
//!
//! The rules adapt the `i-have-adhd` skill by Ayoub Ghriss (MIT, github.com/ayghri/i-have-adhd).
//! One change answers its own evaluation: a cause is named only when the evidence shows it, since
//! "cause, then fix" pushed answers to invent one.

use std::path::Path;

use anvil_adapters::contract::{InboxMessage, MessageLevel};
use anvil_core::brief_mode::{self, Announcement};

/// Source label of the notice, as the agent reads it (`[info][brief-replies]: ...`).
pub const SOURCE: &str = "brief-replies";

const RULES: &str = "ON. The person turned on brief replies (`anvil brief`). Shape every reply to them for a reader who wants the answer, not the journey, until they turn it off:
1. The first line is the answer or the next action: a command, path, value or verdict. Context comes after, and only if it helps.
2. No preamble (\"Let me...\", \"Great question\"), no recap of what you just did, no closing offers (\"Let me know if...\").
3. Work with several steps is a numbered list: the fewest steps that work, one action each.
4. When something is left open, end with one concrete next step.
5. A second issue gets one line at the end, offered separately, never mixed into the answer.
6. At most 5 items per list or group, most relevant first; never drop items when completeness matters.
7. Errors: what failed and the fix. Name a cause only when the evidence shows it; otherwise say it is unknown and give the next check.
8. Always say what failed, was skipped or was not verified: brevity never hides an outcome.
Go long when the task needs it, keeping the shape (no preamble, no closer): they ask you to explain, detail or walk through something; a destructive or irreversible step needs their confirmation; a fix failed three times (name the assumption that may be wrong); the request is truly ambiguous (ask one short question); they ask for options (2 to 4, ranked, recommendation first); a tool, a skill or the harness requires a format.
These rules shape only your replies to the person, in their language. Code, commit messages, docs, memories, task notes and briefs to subagents keep their own standards. Only the person turns this off (the band's selector, `/anvil-brief`, or saying so); when they ask, run `anvil brief off` or `anvil brief on`.";

const REMINDER: &str = "ON. Brief replies (rules given earlier in this session): the answer or next action first; no preamble, recap or closing offer; go long only when they ask for detail or safety needs it.";

const TURNED_OFF: &str = "OFF now. The person turned brief replies off: the earlier brief-reply rules no longer apply; reply at your normal length.";

/// The brief-replies message for a new prompt of `session`, or `None` when there is nothing to say.
pub fn reminder(root: &Path, session: Option<&str>) -> Option<InboxMessage> {
    notice(root, session, false)
}

/// The brief-replies message for a session start, whose context may no longer hold the rules.
pub fn session_start(root: &Path, session: Option<&str>) -> Option<InboxMessage> {
    notice(root, session, true)
}

fn notice(root: &Path, session: Option<&str>, fresh_context: bool) -> Option<InboxMessage> {
    let announced = brief_mode::is_enabled()
        .and_then(|enabled| brief_mode::announce(root, session, enabled, fresh_context));
    match announced {
        Ok(announcement) => announcement.map(message),
        Err(err) => {
            super::error_log::log_hook_error(root, SOURCE, &format!("{err:#}"));
            None
        }
    }
}

/// The text the agent reads for `announcement`.
pub fn message(announcement: Announcement) -> InboxMessage {
    let text = match announcement {
        Announcement::Rules => RULES,
        Announcement::Reminder => REMINDER,
        Announcement::TurnedOff => TURNED_OFF,
    };
    InboxMessage::new(SOURCE, MessageLevel::Info, text.to_owned(), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_keep_their_escape_hatches_and_their_scope() {
        let rules = message(Announcement::Rules).content;
        assert!(rules.starts_with("ON."), "{rules}");
        for needle in ["explain", "destructive", "options", "only when the evidence", "subagents"] {
            assert!(rules.contains(needle), "missing `{needle}`");
        }
        assert!(message(Announcement::Reminder).content.len() < 240);
        assert!(message(Announcement::TurnedOff).content.starts_with("OFF now."));
    }
}
