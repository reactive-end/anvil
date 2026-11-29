//! Serde defaults for `.harness/config.json` fields.

pub(super) fn default_version() -> u32 {
    1
}

pub(super) fn default_tier0_ms() -> u64 {
    500
}

pub(super) fn default_tier1_secs() -> u64 {
    15
}

pub(super) fn default_tier1_timeout_secs() -> u64 {
    300
}

pub(super) fn default_max_lines() -> usize {
    50
}

pub(super) fn default_max_tokens() -> usize {
    1200
}

pub(super) fn default_circuit_breaker_limit() -> u32 {
    3
}

pub(super) fn default_deps_max_age_months() -> u32 {
    24
}

pub(super) const fn default_true() -> bool {
    true
}

pub(super) const fn is_true(value: &bool) -> bool {
    *value
}

pub(super) fn default_allowed_escapes() -> Vec<String> {
    vec!["anvil-allow".to_owned()]
}

pub(super) fn default_sonar_token_env() -> String {
    "SONAR_TOKEN".to_owned()
}

pub(super) fn default_cognitive_max() -> usize {
    15
}

pub(super) fn default_duplication_min_lines() -> usize {
    8
}

pub(super) fn default_tg_max_text_lines() -> usize {
    800
}

pub(super) fn default_tg_max_read_lines() -> usize {
    400
}

pub(super) fn default_tg_max_noise_read_lines() -> usize {
    200
}

pub(super) fn default_tg_max_binary_bytes() -> u64 {
    5 * 1024 * 1024
}

pub(super) fn default_tg_max_pdf_bytes() -> u64 {
    10 * 1024 * 1024
}

pub(super) fn default_tg_max_pdf_pages() -> usize {
    20
}

pub(super) fn default_root_allowlist() -> Vec<String> {
    [
        ".agents",
        ".claude",
        ".gitattributes",
        ".gitignore",
        ".harness",
        ".mcp.json",
        "AGENTS.md",
        "CLAUDE.md",
        "LICENSE",
        "README.md",
        "init.cmd",
        "init.ps1",
        "init.sh",
        "tasks.json",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}
