//! Task ids: ordering, sequential and grouped id allocation, and explicit id validation.

use super::*;

/// Compares two task IDs naturally across optional groups (`T-002 < T-010`, `voz/F002 < voz/F038`).
pub fn compare_task_ids(a: &str, b: &str) -> Ordering {
    let (ga, ca) = split_group_and_code(a);
    let (gb, cb) = split_group_and_code(b);
    ga.cmp(&gb)
        .then_with(|| {
            let (pa, na) = split_id_prefix_num(ca);
            let (pb, nb) = split_id_prefix_num(cb);
            pa.cmp(pb).then_with(|| match (na, nb) {
                (Some(x), Some(y)) => x.cmp(&y),
                (None, Some(_)) => Ordering::Less,
                (Some(_), None) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            })
        })
        .then_with(|| a.cmp(b))
}

pub(super) fn split_group_and_code(id: &str) -> (Option<&str>, &str) {
    match id.split_once('/') {
        Some((g, code)) => (Some(g), code),
        None => (None, id),
    }
}

pub(super) fn split_id_prefix_num(id: &str) -> (&str, Option<u64>) {
    let digit_start = id.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
    if digit_start < id.len()
        && let Ok(num) = id[digit_start..].parse::<u64>()
    {
        return (&id[..digit_start], Some(num));
    }
    (id, None)
}

pub(super) fn resolve_new_task_id(
    repo: &Path,
    group: Option<&str>,
    explicit_id: Option<&str>,
) -> Result<String> {
    match explicit_id {
        Some(raw) => {
            let clean = sanitize_explicit_id(raw)?;
            let full = match group {
                Some(g) => format!("{g}/{clean}"),
                None => clean,
            };
            let valid = validate_task_id_path(&full)?;
            if task_dir(repo, &valid).join("meta.json").exists() {
                bail!("task `{valid}` already exists");
            }
            Ok(valid)
        }
        None => next_sequential_task_id_in(repo, group),
    }
}

pub(super) fn next_sequential_task_id(repo: &Path) -> Result<String> {
    next_sequential_task_id_in(repo, None)
}

pub(super) fn next_sequential_task_id_in(repo: &Path, group: Option<&str>) -> Result<String> {
    let scan_dir = match group {
        Some(g) => tasks_root(repo).join(g),
        None => tasks_root(repo),
    };
    let mut max_num = 0u32;
    if scan_dir.is_dir() {
        let rd = fs::read_dir(&scan_dir)
            .with_context(|| format!("failed to read {}", scan_dir.display()))?;
        for entry in rd.flatten() {
            if let Some(name) = entry.file_name().to_str()
                && let Some(num) = parse_short_seq_id(name)
            {
                max_num = max_num.max(num);
            }
        }
    }
    let prefix = group.map_or_else(String::new, |g| format!("{g}/"));
    let mut next = max_num.saturating_add(1).max(1);
    while task_dir(repo, &format!("{prefix}T-{next:03}")).exists() {
        next = next.saturating_add(1);
    }
    Ok(format!("{prefix}T-{next:03}"))
}

pub(super) fn parse_short_seq_id(id: &str) -> Option<u32> {
    let digits = id.strip_prefix("T-")?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse::<u32>().ok())
        .flatten()
}

pub(super) fn sanitize_explicit_id(raw: &str) -> Result<String> {
    let clean: String = raw
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '-' })
        .collect();
    let trimmed = clean.trim_matches('-');
    if trimmed.is_empty() {
        bail!("task ID `{raw}` must contain alphanumeric characters");
    }
    Ok(trimmed.to_owned())
}
