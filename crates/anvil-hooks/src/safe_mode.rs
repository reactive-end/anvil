//! The safe-mode notice for a new prompt: while the user has Anvil unlocked, the agent works without
//! stopping to ask; once it is locked again, one notice says the earlier instruction no longer holds.

use std::path::Path;

use anvil_adapters::contract::{InboxMessage, MessageLevel};
use anvil_core::safe_mode::{self, Announcement};

/// Source label of the notice, as the agent reads it (`[info][safe-mode]: ...`).
pub const SOURCE: &str = "safe-mode";

const OFF: &str = "OFF. The user unlocked Anvil so you can work without them: do not stop to ask for confirmation or to choose between options. Take the reasonable choice, say what you assumed, and finish the task. Anvil lets risky commands through without asking; it still refuses denied commands, secret files, code it cannot inspect and changes to its own guard, so work around those or leave them for the user. Only the user locks it again.";

const TURNED_ON: &str = "ON again. The user locked Anvil: the earlier instruction to work without asking no longer applies. Ask before risky steps and when a choice is theirs.";

/// The notice for a new prompt, or `None` while safe mode is on and the agent already knows.
pub fn reminder(root: &Path) -> Option<InboxMessage> {
    let announcement = safe_mode::next_announcement(root).unwrap_or_else(|err| {
        super::error_log::log_hook_error(root, SOURCE, &format!("{err:#}"));
        (!safe_mode::is_enabled(root)).then_some(Announcement::Off)
    })?;
    let text = match announcement {
        Announcement::Off => OFF,
        Announcement::TurnedOn => TURNED_ON,
    };
    Some(InboxMessage::new(SOURCE, MessageLevel::Info, text.to_owned(), None))
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn unlocked_prompts_carry_the_notice_until_the_user_locks_anvil_again() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        assert!(reminder(root).is_none());
        safe_mode::set_enabled(root, false).unwrap();
        for _ in 0..2 {
            let notice = reminder(root).expect("off notice");
            assert_eq!(notice.source, SOURCE);
            assert!(notice.content.starts_with("OFF."), "{}", notice.content);
        }
        safe_mode::set_enabled(root, true).unwrap();
        assert!(reminder(root).expect("on notice").content.starts_with("ON again."));
        assert!(reminder(root).is_none());
    }
}
