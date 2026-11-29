//! Frame rendering: headers, option rows, footers, and terminal-width truncation.

use super::*;

pub(super) fn draw_frame(out: &mut io::Stdout, prev_lines: u16, lines: &[String]) -> Result<()> {
    clear_frame(out, prev_lines)?;
    for line in lines {
        write!(out, "{line}\r\n")?;
    }
    out.flush()?;
    Ok(())
}

pub(super) fn clear_frame(out: &mut io::Stdout, prev_lines: u16) -> Result<()> {
    execute!(out, cursor::MoveToColumn(0))?;
    if prev_lines > 0 {
        execute!(out, cursor::MoveUp(prev_lines))?;
    }
    execute!(out, terminal::Clear(ClearType::FromCursorDown))?;
    out.flush()?;
    Ok(())
}

pub(super) fn render_select_frame(
    title: &str,
    subtitle: Option<&str>,
    options: &[SelectOption],
    cursor_idx: usize,
) -> Vec<String> {
    const MAX_ROWS: usize = 14;
    let cols = term_cols();
    let label_width = max_label_width(options, cols);
    let mut lines = render_header(title, subtitle, cols);
    let (start, end) = visible_window(options.len(), cursor_idx, MAX_ROWS);
    if start > 0 {
        lines.push(format!("  {C_DIM}│    ↑ {start} more above{C_RESET}"));
    }
    for (idx, opt) in options.iter().enumerate().take(end).skip(start) {
        let active = idx == cursor_idx;
        let pointer = if active { format!("{C_DIAMOND}▸{C_RESET}") } else { " ".to_owned() };
        let bullet =
            if active { format!("{C_ACTIVE}●{C_RESET}") } else { format!("{C_DIM}○{C_RESET}") };
        lines.push(format_option_row(opt, active, &pointer, &bullet, label_width, cols));
    }
    if end < options.len() {
        lines.push(format!("  {C_DIM}│    ↓ {} more below{C_RESET}", options.len() - end));
    }
    lines.push(format!("  {C_DIM}│{C_RESET}"));
    lines.push(format_footer("↑/↓ move · Enter confirm · Esc cancel", cols));
    lines
}

pub(super) fn visible_window(len: usize, cursor: usize, max_rows: usize) -> (usize, usize) {
    if len <= max_rows {
        return (0, len);
    }
    let start = cursor.saturating_sub(max_rows / 2).min(len - max_rows);
    (start, start + max_rows)
}

pub(super) fn render_multi_frame(
    title: &str,
    subtitle: Option<&str>,
    options: &[SelectOption],
    state: &MultiSelectState,
) -> Vec<String> {
    let cols = term_cols();
    let label_width = max_label_width(options, cols);
    let mut lines = render_header(title, subtitle, cols);
    for (idx, opt) in options.iter().enumerate() {
        let active = idx == state.cursor;
        let checked = state.selected.get(idx).copied().unwrap_or(false);
        let pointer = if active { format!("{C_DIAMOND}▸{C_RESET}") } else { " ".to_owned() };
        let mark =
            if checked { format!("{C_GREEN}■{C_RESET}") } else { format!("{C_DIM}□{C_RESET}") };
        lines.push(format_option_row(opt, active, &pointer, &mark, label_width, cols));
    }
    lines.push(format!("  {C_DIM}│{C_RESET}"));
    lines.push(format_footer(
        "↑/↓ move · Space toggle · a toggle all · Enter confirm · Esc cancel",
        cols,
    ));
    lines
}

pub(super) fn render_text_frame(title: &str, state: &TextInputState) -> Vec<String> {
    let cols = term_cols();
    let mut lines = render_header(title, None, cols);
    let max_body = cols.saturating_sub(10);
    let shown = if state.value.is_empty() {
        let ph = truncate_plain(&state.default_value, max_body);
        format!("{C_DIM}{ph}{C_RESET}{C_ACTIVE}█{C_RESET}")
    } else {
        let val = truncate_plain(&state.value, max_body);
        format!("{C_CYAN}{val}{C_RESET}{C_ACTIVE}█{C_RESET}")
    };
    lines.push(format!("  {C_DIM}│{C_RESET}  {C_DIAMOND}▸{C_RESET} {shown}"));
    lines.push(format!("  {C_DIM}│{C_RESET}"));
    lines.push(format_footer("Type URL or press Enter for default · Esc cancel", cols));
    lines
}

pub(super) fn render_header(title: &str, subtitle: Option<&str>, cols: usize) -> Vec<String> {
    let mut lines = Vec::with_capacity(3);
    let t = truncate_plain(title, cols.saturating_sub(6));
    lines.push(format!("  {C_DIAMOND}◆{C_RESET}  {C_WHITE}{t}{C_RESET}"));
    if let Some(sub) = subtitle {
        let s = truncate_plain(sub, cols.saturating_sub(6));
        lines.push(format!("  {C_DIM}│{C_RESET}  {C_DIM}{s}{C_RESET}"));
    }
    lines.push(format!("  {C_DIM}│{C_RESET}"));
    lines
}

pub(super) fn format_option_row(
    opt: &SelectOption,
    active: bool,
    pointer: &str,
    glyph: &str,
    label_width: usize,
    cols: usize,
) -> String {
    let label_plain = truncate_plain(&opt.label, label_width);
    let pad = " ".repeat(label_width.saturating_sub(label_plain.chars().count()));
    let avail_hint = cols.saturating_sub(11 + label_width);
    let hint_plain = if opt.hint.is_empty() || avail_hint < 6 {
        String::new()
    } else {
        format!("  {}", truncate_plain(&opt.hint, avail_hint.saturating_sub(2)))
    };
    let (lc, hc) = if active { (C_ACTIVE, C_HINT_ACT) } else { (C_SILVER, C_DIM) };
    format!(
        "  {C_DIM}│{C_RESET}  {pointer} {glyph} {lc}{label_plain}{C_RESET}{pad}{hc}{hint_plain}{C_RESET}"
    )
}

pub(super) fn format_footer(hint: &str, cols: usize) -> String {
    let h = truncate_plain(hint, cols.saturating_sub(6));
    format!("  {C_DIM}└  {h}{C_RESET}")
}

pub(super) fn print_collapsed(label: &str, summary: &str) -> Result<()> {
    let mut out = io::stdout();
    writeln!(out, "  {C_GREEN}◇{C_RESET}  {C_WHITE}{label}{C_RESET}")?;
    writeln!(out, "  {C_DIM}│{C_RESET}  {C_CYAN}{summary}{C_RESET}")?;
    writeln!(out, "  {C_DIM}│{C_RESET}")?;
    out.flush()?;
    Ok(())
}

pub(super) fn print_cancelled() -> Result<()> {
    let mut out = io::stdout();
    writeln!(out, "  {C_RED}■{C_RESET}  {C_DIM}Initialization cancelled{C_RESET}")?;
    out.flush()?;
    Ok(())
}

pub(super) fn format_multi_summary(options: &[SelectOption], selected: &[bool]) -> String {
    let chosen: Vec<&str> = options
        .iter()
        .zip(selected.iter())
        .filter_map(|(o, on)| on.then_some(o.label.as_str()))
        .collect();
    if chosen.is_empty() { "None (SonarQube disabled)".to_owned() } else { chosen.join(", ") }
}

pub(super) fn max_label_width(options: &[SelectOption], cols: usize) -> usize {
    let raw_max = options.iter().map(|o| o.label.chars().count()).max().unwrap_or(12);
    raw_max.min(cols.saturating_sub(18).max(12))
}

pub(super) fn term_cols() -> usize {
    terminal::size().map(|(w, _)| usize::from(w)).unwrap_or(80).max(40)
}

pub(super) fn truncate_plain(s: &str, max_cols: usize) -> String {
    if max_cols == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_cols {
        return s.to_owned();
    }
    if max_cols == 1 {
        return "…".to_owned();
    }
    let mut out: String = s.chars().take(max_cols - 1).collect();
    out.push('…');
    out
}
