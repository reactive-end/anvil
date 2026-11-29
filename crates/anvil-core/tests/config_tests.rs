use anyhow::Result;
use tempfile::TempDir;

use anvil_core::config::{
    AdapterTarget, AnvilConfig, MobileQaDriver, QaDriverConfig, StackKind, ToolKind, WebQaDriver,
};
use anvil_core::traits::Language;

#[test]
fn config_defaults_match_spec() {
    let cfg = AnvilConfig::default();
    assert_eq!(cfg.version, 1);
    assert_eq!(cfg.circuit_breaker_limit, 3);
    assert_eq!(cfg.deps_max_age_months, 24);
    assert_eq!(cfg.tier_budgets.tier0_ms, 500);
    assert_eq!(cfg.tier_budgets.tier1_secs, 15);
    assert_eq!(cfg.tier_budgets.tier1_timeout().as_secs(), 300);
    assert_eq!(cfg.tier_budgets.compressor_max_lines, 50);
    assert_eq!(cfg.tier_budgets.compressor_max_tokens, 1200);
    assert!(cfg.root_allowlist.iter().any(|s| s == "tasks.json"));
    assert!(cfg.allowed_escapes.iter().any(|s| s == "anvil-allow"));
}

#[test]
fn config_roundtrip_save_and_load() -> Result<()> {
    let tmp = TempDir::new()?;
    let cfg = AnvilConfig {
        stacks: vec![StackKind::React, StackKind::NestJs],
        tools: vec![ToolKind::Eslint, ToolKind::Vitest],
        qa_driver: QaDriverConfig {
            web: WebQaDriver::Playwright,
            mobile: MobileQaDriver::Roborazzi,
        },
        ..Default::default()
    };

    cfg.save(tmp.path())?;
    assert!(AnvilConfig::path(tmp.path()).exists());

    let loaded = AnvilConfig::load(tmp.path())?;
    assert_eq!(loaded, cfg);
    Ok(())
}

#[test]
fn config_load_or_default_handles_missing_and_invalid() -> Result<()> {
    let tmp = TempDir::new()?;
    let fallback = AnvilConfig::load_or_default(tmp.path())?;
    assert_eq!(fallback, AnvilConfig::default());

    let cfg_path = AnvilConfig::path(tmp.path());
    if let Some(parent) = cfg_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cfg_path, "{ not valid json")?;
    assert!(AnvilConfig::load_or_default(tmp.path()).is_err());
    Ok(())
}

#[test]
fn language_rust_serializes_as_snake_case() -> Result<()> {
    let json = serde_json::to_string(&Language::Rust)?;
    assert_eq!(json, "\"rust\"");
    let decoded: Language = serde_json::from_str(&json)?;
    assert_eq!(decoded, Language::Rust);
    Ok(())
}

#[test]
fn config_load_strips_utf8_bom_and_kotlin_allowlist_populated() -> Result<()> {
    let tmp = TempDir::new()?;
    let cfg_path = AnvilConfig::path(tmp.path());
    if let Some(parent) = cfg_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bom_json = format!("\u{feff}{}", serde_json::to_string_pretty(&AnvilConfig::default())?);
    std::fs::write(&cfg_path, bom_json)?;
    let loaded = AnvilConfig::load(tmp.path())?;
    assert_eq!(loaded.version, 1);

    let detection = anvil_core::stack_detector::WorkspaceDetection {
        is_multi_repo: false,
        repos: vec![anvil_core::stack_detector::DetectedRepo {
            name: "demo".to_owned(),
            rel_path: ".".to_owned(),
            stacks: vec![StackKind::KotlinAndroid],
            tools: vec![],
            has_git: false,
        }],
    };
    let mut cfg = AnvilConfig::default();
    detection.apply_to_config(&mut cfg);
    assert!(cfg.root_allowlist.iter().any(|x| x == "app"));
    assert!(cfg.root_allowlist.iter().any(|x| x == "gradlew.bat"));
    assert!(cfg.root_allowlist.iter().any(|x| x == "build.gradle.kts"));
    Ok(())
}

#[test]
fn adapter_target_parses_cursor_windsurf_codex() -> Result<()> {
    let cursor = AdapterTarget::parse_cli("cursor")?.expect("cursor");
    assert_eq!(cursor, AdapterTarget::Cursor);
    assert!(cursor.includes_cursor());
    assert!(!cursor.includes_windsurf());

    let windsurf = AdapterTarget::parse_cli("Windsurf")?.expect("windsurf");
    assert_eq!(windsurf, AdapterTarget::Windsurf);
    assert!(windsurf.includes_windsurf());

    let codex = AdapterTarget::parse_cli("CODEX")?.expect("codex");
    assert_eq!(codex, AdapterTarget::Codex);
    assert!(codex.includes_codex());

    assert!(!AdapterTarget::All.includes_cursor());
    assert!(!AdapterTarget::All.includes_windsurf());
    assert!(!AdapterTarget::All.includes_codex());
    assert!(AdapterTarget::parse_cli("unknown-ide").is_err());
    Ok(())
}

#[test]
fn save_keeps_keys_this_version_does_not_know() -> Result<()> {
    let dir = TempDir::new()?;
    std::fs::create_dir_all(dir.path().join(".harness"))?;
    std::fs::write(
        dir.path().join(".harness/config.json"),
        r#"{ "version": 1, "future_feature": { "mode": "strict" }, "team_note": "keep me" }"#,
    )?;
    let mut cfg = AnvilConfig::load(dir.path())?;
    cfg.circuit_breaker_limit = 5;
    cfg.save(dir.path())?;
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join(".harness/config.json"))?)?;
    assert_eq!(saved["future_feature"]["mode"], "strict");
    assert_eq!(saved["team_note"], "keep me");
    assert_eq!(saved["circuit_breaker_limit"], 5);
    Ok(())
}
