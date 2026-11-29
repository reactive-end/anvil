//! Interactive Clack-style arrow-key TUI prompts for `anvil init`.

use std::io::{self, IsTerminal, Write};

use anyhow::Result;
use crossterm::cursor;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{self, ClearType};

mod render;
mod state;

use render::*;
use state::*;

const C_RESET: &str = "\x1b[0m";
const C_DIAMOND: &str = "\x1b[1;38;5;208m";
const C_ACTIVE: &str = "\x1b[1;38;5;214m";
const C_WHITE: &str = "\x1b[1;97m";
const C_CYAN: &str = "\x1b[36m";
const C_GREEN: &str = "\x1b[1;32m";
const C_RED: &str = "\x1b[1;31m";
const C_DIM: &str = "\x1b[90m";
const C_SILVER: &str = "\x1b[38;5;248m";
const C_HINT_ACT: &str = "\x1b[38;5;250m";

/// A selectable option displayed in [`select`] or [`multi_select`].
#[derive(Debug, Clone)]
pub struct SelectOption {
    pub label: String,
    pub hint: String,
}

impl SelectOption {
    /// Creates an option with a primary label and secondary hint.
    pub fn new(label: impl Into<String>, hint: impl Into<String>) -> Self {
        Self { label: label.into(), hint: hint.into() }
    }
}

/// Result of an interactive TUI prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptOutcome<T> {
    Confirmed(T),
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyAction {
    Continue,
    Confirm,
    Cancel,
}

struct RawModeGuard;

impl RawModeGuard {
    fn enter() -> Result<Self> {
        terminal::enable_raw_mode()?;
        if let Err(err) = execute!(io::stdout(), cursor::Hide) {
            let _ = terminal::disable_raw_mode();
            return Err(err.into());
        }
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let mut out = io::stdout();
        let _ = execute!(out, cursor::Show);
        let _ = terminal::disable_raw_mode();
    }
}

fn is_cancel(code: KeyCode, mods: KeyModifiers) -> bool {
    matches!(code, KeyCode::Esc)
        || (matches!(code, KeyCode::Char('c' | 'C')) && mods.contains(KeyModifiers::CONTROL))
}

/// Returns `true` when real TTY arrow-key prompts should be rendered.
pub fn is_interactive_tui() -> bool {
    io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && std::env::var_os("ANVIL_INIT_FORCE_PROMPT").is_none()
}

/// Interactive single-choice arrow-key menu matching Anvil's forged-steel/amber aesthetic.
pub fn select(
    title: &str,
    collapsed_label: &str,
    subtitle: Option<&str>,
    options: &[SelectOption],
    default_idx: usize,
) -> Result<PromptOutcome<usize>> {
    select_with_mode(title, collapsed_label, subtitle, options, default_idx, true)
}

/// Same arrow-key menu without printing a collapsed summary line (useful for directory navigation).
pub fn select_transient(
    title: &str,
    subtitle: Option<&str>,
    options: &[SelectOption],
    default_idx: usize,
) -> Result<PromptOutcome<usize>> {
    select_with_mode(title, "", subtitle, options, default_idx, false)
}

/// Prints a single completed step on the Clack rail (`◇  <label>` / `│  <value>`).
pub fn emit_collapsed(label: &str, summary: &str) -> Result<()> {
    print_collapsed(label, summary)
}

fn select_with_mode(
    title: &str,
    collapsed_label: &str,
    subtitle: Option<&str>,
    options: &[SelectOption],
    default_idx: usize,
    collapse: bool,
) -> Result<PromptOutcome<usize>> {
    if options.is_empty() {
        return Ok(PromptOutcome::Cancelled);
    }
    let mut state = SelectState::new(options.len(), default_idx);
    let outcome = run_loop(|out, prev| {
        let lines = render_select_frame(title, subtitle, options, state.cursor);
        draw_frame(out, *prev, &lines)?;
        *prev = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        read_key_action(|c, m| state.apply_key(c, m))
    })?;
    if outcome == KeyAction::Cancel {
        print_cancelled()?;
        return Ok(PromptOutcome::Cancelled);
    }
    if collapse {
        print_collapsed(collapsed_label, &options[state.cursor].label)?;
    }
    Ok(PromptOutcome::Confirmed(state.cursor))
}

/// Interactive multi-choice checklist (`Space` toggle, `a` toggle-all, `Enter` confirm).
pub fn multi_select(
    title: &str,
    collapsed_label: &str,
    subtitle: Option<&str>,
    options: &[SelectOption],
    defaults: &[bool],
) -> Result<PromptOutcome<Vec<bool>>> {
    if options.is_empty() {
        return Ok(PromptOutcome::Confirmed(Vec::new()));
    }
    let mut state = MultiSelectState::new(options.len(), defaults);
    let outcome = run_loop(|out, prev| {
        let lines = render_multi_frame(title, subtitle, options, &state);
        draw_frame(out, *prev, &lines)?;
        *prev = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        read_key_action(|c, m| state.apply_key(c, m))
    })?;
    if outcome == KeyAction::Cancel {
        print_cancelled()?;
        return Ok(PromptOutcome::Cancelled);
    }
    let summary = format_multi_summary(options, &state.selected);
    print_collapsed(collapsed_label, &summary)?;
    Ok(PromptOutcome::Confirmed(state.selected))
}

/// Interactive single-line text input styled on the same Clack rail.
pub fn text_input(
    title: &str,
    collapsed_label: &str,
    default_value: &str,
) -> Result<PromptOutcome<String>> {
    let mut state = TextInputState::new(default_value);
    let outcome = run_loop(|out, prev| {
        let lines = render_text_frame(title, &state);
        draw_frame(out, *prev, &lines)?;
        *prev = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        read_key_action(|c, m| state.apply_key(c, m))
    })?;
    if outcome == KeyAction::Cancel {
        print_cancelled()?;
        return Ok(PromptOutcome::Cancelled);
    }
    let val = state.resolved();
    print_collapsed(collapsed_label, &val)?;
    Ok(PromptOutcome::Confirmed(val))
}

fn run_loop<F>(mut step: F) -> Result<KeyAction>
where
    F: FnMut(&mut io::Stdout, &mut u16) -> Result<KeyAction>,
{
    let _guard = RawModeGuard::enter()?;
    let mut out = io::stdout();
    let mut prev_lines: u16 = 0;
    loop {
        let action = step(&mut out, &mut prev_lines)?;
        if action != KeyAction::Continue {
            clear_frame(&mut out, prev_lines)?;
            return Ok(action);
        }
    }
}

fn read_key_action<F>(mut on_key: F) -> Result<KeyAction>
where
    F: FnMut(KeyCode, KeyModifiers) -> KeyAction,
{
    loop {
        if let Event::Key(ev) = event::read()? {
            if ev.kind == KeyEventKind::Release {
                continue;
            }
            return Ok(on_key(ev.code, ev.modifiers));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_state_wraps_and_confirms() {
        let mut st = SelectState::new(3, 0);
        assert_eq!(st.apply_key(KeyCode::Up, KeyModifiers::NONE), KeyAction::Continue);
        assert_eq!(st.cursor, 2);
        assert_eq!(st.apply_key(KeyCode::Down, KeyModifiers::NONE), KeyAction::Continue);
        assert_eq!(st.cursor, 0);
        assert_eq!(st.apply_key(KeyCode::Char('j'), KeyModifiers::NONE), KeyAction::Continue);
        assert_eq!(st.cursor, 1);
        assert_eq!(st.apply_key(KeyCode::Char('k'), KeyModifiers::NONE), KeyAction::Continue);
        assert_eq!(st.cursor, 0);
        assert_eq!(st.apply_key(KeyCode::Enter, KeyModifiers::NONE), KeyAction::Confirm);
        assert_eq!(st.apply_key(KeyCode::Esc, KeyModifiers::NONE), KeyAction::Cancel);
        assert_eq!(st.apply_key(KeyCode::Char('c'), KeyModifiers::CONTROL), KeyAction::Cancel);
    }

    #[test]
    fn multi_select_toggles_item_and_all() {
        let mut st = MultiSelectState::new(3, &[false, false, false]);
        assert_eq!(st.apply_key(KeyCode::Char(' '), KeyModifiers::NONE), KeyAction::Continue);
        assert_eq!(st.selected, vec![true, false, false]);
        assert_eq!(st.apply_key(KeyCode::Down, KeyModifiers::NONE), KeyAction::Continue);
        assert_eq!(st.cursor, 1);
        assert_eq!(st.apply_key(KeyCode::Char('a'), KeyModifiers::NONE), KeyAction::Continue);
        assert_eq!(st.selected, vec![true, true, true]);
        assert_eq!(st.apply_key(KeyCode::Char('a'), KeyModifiers::NONE), KeyAction::Continue);
        assert_eq!(st.selected, vec![false, false, false]);
    }

    #[test]
    fn text_input_resolves_default_or_typed() {
        let mut st = TextInputState::new("http://localhost:9000");
        assert_eq!(st.resolved(), "http://localhost:9000");
        st.apply_key(KeyCode::Char('h'), KeyModifiers::NONE);
        st.apply_key(KeyCode::Char('i'), KeyModifiers::NONE);
        assert_eq!(st.resolved(), "hi");
        st.apply_key(KeyCode::Backspace, KeyModifiers::NONE);
        assert_eq!(st.resolved(), "h");
        assert_eq!(st.apply_key(KeyCode::Enter, KeyModifiers::NONE), KeyAction::Confirm);
    }

    #[test]
    fn truncate_plain_handles_unicode_safely() {
        assert_eq!(truncate_plain("áéíóú", 4), "áéí…");
        assert_eq!(truncate_plain("abc", 5), "abc");
        assert_eq!(truncate_plain("abc", 1), "…");
        assert_eq!(truncate_plain("abc", 0), "");
    }
}
