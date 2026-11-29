//! Migrating legacy task ids to short sequential codes.

use super::*;

/// Renames legacy `T-YYYYMMDD-<ULID>` task folders chronologically to short codes (`T-001`, ...).
pub fn migrate_legacy_task_ids(repo: &Path) -> Result<Vec<(String, String)>> {
    let root = tasks_root(repo);
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let lock_path = repo.join(".harness/.state/tasks-id.lock");
    let renamed = with_file_lock(&lock_path, ID_LOCK_TIMEOUT_MS, || {
        let mut legacy = collect_legacy_metas(&root)?;
        legacy.sort_by(|a, b| {
            a.created_at.cmp(&b.created_at).then_with(|| a.task_id.cmp(&b.task_id))
        });
        let mut pairs = Vec::with_capacity(legacy.len());
        for meta in legacy {
            let new_id = migrate_one_legacy_dir(repo, &meta)?;
            pairs.push((meta.task_id, new_id));
        }
        Ok(pairs)
    })?;
    if !renamed.is_empty() {
        update_active_task_after_migration(repo, &renamed);
        let _ = crate::builder::build_root_tasks_json(repo)?;
    }
    Ok(renamed)
}

pub(super) fn update_active_task_after_migration(repo: &Path, renamed: &[(String, String)]) {
    let lock = crate::active::active_task_lock_path(repo);
    let _ = with_file_lock(&lock, 2_000, || {
        if let Ok(Some(mut active)) = crate::active::load_active_task_unlocked(repo)
            && let Some((_, new_id)) = renamed.iter().find(|(old, _)| old == &active.task_id)
        {
            active.task_id = new_id.clone();
            let _ = crate::active::save_active_task_unlocked(repo, &active);
        }
        Ok(())
    });
}

pub(super) fn collect_legacy_metas(root: &Path) -> Result<Vec<TaskMeta>> {
    let mut out = Vec::new();
    for entry in
        fs::read_dir(root).with_context(|| format!("failed to read {}", root.display()))?.flatten()
    {
        let dir = entry.path();
        if !dir.is_dir() || !dir.join("meta.json").is_file() {
            continue;
        }
        if entry.file_name().to_str().is_some_and(is_legacy_task_id) {
            out.push(read_json_file::<TaskMeta>(&dir.join("meta.json"))?);
        }
    }
    Ok(out)
}

pub(super) fn is_legacy_task_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("T-") else {
        return false;
    };
    let Some((date, ulid)) = rest.split_once('-') else {
        return false;
    };
    date.len() == 8
        && date.bytes().all(|b| b.is_ascii_digit())
        && ulid.len() >= 8
        && ulid.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub(super) fn migrate_one_legacy_dir(repo: &Path, meta: &TaskMeta) -> Result<String> {
    let new_id = next_sequential_task_id(repo)?;
    let old_dir = task_dir(repo, &meta.task_id);
    let mut updated_meta = meta.clone();
    updated_meta.task_id = new_id.clone();
    atomic_write_json(&old_dir.join("meta.json"), &updated_meta)?;

    let entries_dir = old_dir.join("entries");
    if entries_dir.is_dir() {
        for item in fs::read_dir(&entries_dir)?.flatten() {
            let p = item.path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") {
                let mut e: TaskEntry = read_json_file(&p)?;
                e.task_id = new_id.clone();
                atomic_write_json(&p, &e)?;
            }
        }
    }
    fs::rename(&old_dir, task_dir(repo, &new_id))
        .with_context(|| format!("failed to rename {} -> {new_id}", old_dir.display()))?;
    let _ = write_task_progress_md(repo, &new_id);
    Ok(new_id)
}
