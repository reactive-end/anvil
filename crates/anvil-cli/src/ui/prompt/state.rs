//! Key handling state for the select, multi-select, and text prompts.

use super::*;

#[derive(Debug, Clone)]
pub(super) struct SelectState {
    pub(super) cursor: usize,
    pub(super) len: usize,
}

impl SelectState {
    pub(super) fn new(len: usize, default_idx: usize) -> Self {
        let cursor = if len == 0 { 0 } else { default_idx.min(len - 1) };
        Self { cursor, len }
    }

    pub(super) fn move_up(&mut self) {
        if self.len > 0 {
            self.cursor = if self.cursor == 0 { self.len - 1 } else { self.cursor - 1 };
        }
    }

    pub(super) fn move_down(&mut self) {
        if self.len > 0 {
            self.cursor = (self.cursor + 1) % self.len;
        }
    }

    pub(super) fn apply_key(&mut self, code: KeyCode, mods: KeyModifiers) -> KeyAction {
        if is_cancel(code, mods) {
            return KeyAction::Cancel;
        }
        match code {
            KeyCode::Up | KeyCode::Char('k') => self.move_up(),
            KeyCode::Down | KeyCode::Char('j') => self.move_down(),
            KeyCode::Enter => return KeyAction::Confirm,
            _ => {}
        }
        KeyAction::Continue
    }
}

#[derive(Debug, Clone)]
pub(super) struct MultiSelectState {
    pub(super) cursor: usize,
    pub(super) selected: Vec<bool>,
}

impl MultiSelectState {
    pub(super) fn new(len: usize, defaults: &[bool]) -> Self {
        let selected = (0..len).map(|i| defaults.get(i).copied().unwrap_or(false)).collect();
        Self { cursor: 0, selected }
    }

    pub(super) fn move_up(&mut self) {
        let len = self.selected.len();
        if len > 0 {
            self.cursor = if self.cursor == 0 { len - 1 } else { self.cursor - 1 };
        }
    }

    pub(super) fn move_down(&mut self) {
        let len = self.selected.len();
        if len > 0 {
            self.cursor = (self.cursor + 1) % len;
        }
    }

    pub(super) fn toggle_current(&mut self) {
        if let Some(slot) = self.selected.get_mut(self.cursor) {
            *slot = !*slot;
        }
    }

    pub(super) fn toggle_all(&mut self) {
        let target = !self.selected.iter().all(|v| *v);
        self.selected.fill(target);
    }

    pub(super) fn apply_key(&mut self, code: KeyCode, mods: KeyModifiers) -> KeyAction {
        if is_cancel(code, mods) {
            return KeyAction::Cancel;
        }
        match code {
            KeyCode::Up | KeyCode::Char('k') => self.move_up(),
            KeyCode::Down | KeyCode::Char('j') => self.move_down(),
            KeyCode::Char(' ') => self.toggle_current(),
            KeyCode::Char('a') => self.toggle_all(),
            KeyCode::Enter => return KeyAction::Confirm,
            _ => {}
        }
        KeyAction::Continue
    }
}

#[derive(Debug, Clone)]
pub(super) struct TextInputState {
    pub(super) value: String,
    pub(super) default_value: String,
}

impl TextInputState {
    pub(super) fn new(default_value: &str) -> Self {
        Self { value: String::new(), default_value: default_value.to_owned() }
    }

    pub(super) fn apply_key(&mut self, code: KeyCode, mods: KeyModifiers) -> KeyAction {
        if is_cancel(code, mods) {
            return KeyAction::Cancel;
        }
        match code {
            KeyCode::Enter => return KeyAction::Confirm,
            KeyCode::Backspace => {
                self.value.pop();
            }
            KeyCode::Char(ch)
                if !mods.contains(KeyModifiers::CONTROL) && !mods.contains(KeyModifiers::ALT) =>
            {
                self.value.push(ch);
            }
            _ => {}
        }
        KeyAction::Continue
    }

    pub(super) fn resolved(&self) -> String {
        let trimmed = self.value.trim();
        if trimmed.is_empty() { self.default_value.clone() } else { trimmed.to_owned() }
    }
}
