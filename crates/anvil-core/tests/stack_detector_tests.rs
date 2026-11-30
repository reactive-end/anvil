use std::fs;
use std::path::Path;

use anyhow::Result;
use tempfile::TempDir;

use anvil_core::config::{AnvilConfig, StackKind, ToolKind};
use anvil_core::stack_detector::detect_workspace;

fn write_file(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)?;
    Ok(())
}

#[test]
fn detects_single_repo_react_vite_eslint_sonar() -> Result<()> {
    let tmp = TempDir::new()?;
    write_file(
        &tmp.path().join("package.json"),
        r#"{"dependencies":{"react":"19.0.0"},"devDependencies":{"vite":"6.0.0","vitest":"3.0.0","eslint":"9.0.0"}}"#,
    )?;
    write_file(&tmp.path().join("tsconfig.json"), "{}")?;
    write_file(&tmp.path().join("vite.config.ts"), "")?;
    write_file(&tmp.path().join("sonar-project.properties"), "")?;

    let det = detect_workspace(tmp.path())?;
    assert!(!det.is_multi_repo);
    assert_eq!(det.repos.len(), 1);
    let repo = &det.repos[0];
    assert!(repo.stacks.contains(&StackKind::React));
    assert!(repo.stacks.contains(&StackKind::Vite));
    assert!(repo.stacks.contains(&StackKind::TypeScript));
    assert!(repo.tools.contains(&ToolKind::Vitest));
    assert!(repo.tools.contains(&ToolKind::Eslint));
    assert!(repo.tools.contains(&ToolKind::SonarQube));
    assert!(repo.tools.contains(&ToolKind::Tsc));
    Ok(())
}

#[test]
fn detects_multi_repo_workspace_like_fliiper_centinela() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();

    // Angular + Biome frontend
    write_file(
        &root.join("fliiper-front/package.json"),
        r#"{"dependencies":{"@angular/core":"19.0.0"},"devDependencies":{"jest":"29.0.0"}}"#,
    )?;
    write_file(&root.join("fliiper-front/angular.json"), "{}")?;
    write_file(&root.join("fliiper-front/tsconfig.app.json"), "{}")?;
    write_file(&root.join("fliiper-front/biome.json"), "{}")?;

    // NestJS backend
    write_file(
        &root.join("fliiper-api/package.json"),
        r#"{"dependencies":{"@nestjs/core":"11.0.0"}}"#,
    )?;
    write_file(&root.join("fliiper-api/nest-cli.json"), "{}")?;
    write_file(&root.join("fliiper-api/tsconfig.json"), "{}")?;

    // Python worker
    write_file(
        &root.join("centinela-ml/pyproject.toml"),
        "[tool.ruff]\n[tool.pytest.ini_options]\n",
    )?;

    // Kotlin Android + Roborazzi
    write_file(
        &root.join("fliiper-android/build.gradle.kts"),
        "plugins { id(\"io.github.takahirom.roborazzi\") }\n",
    )?;

    // Flutter mobile
    write_file(&root.join("fliiper-flutter/pubspec.yaml"), "name: fliiper\n")?;

    // Expo RN app
    write_file(
        &root.join("fliiper-expo/package.json"),
        r#"{"dependencies":{"expo":"52.0.0","react-native":"0.76.0"}}"#,
    )?;
    write_file(&root.join("fliiper-expo/app.config.ts"), "")?;

    let det = detect_workspace(root)?;
    assert!(det.is_multi_repo);
    assert_eq!(det.repos.len(), 6);

    let mut cfg = AnvilConfig::default();
    det.apply_to_config(&mut cfg);
    assert_eq!(cfg.subrepos.len(), 6);
    assert!(cfg.stacks.contains(&StackKind::Angular));
    assert!(cfg.stacks.contains(&StackKind::NestJs));
    assert!(cfg.stacks.contains(&StackKind::Python));
    assert!(cfg.stacks.contains(&StackKind::KotlinAndroid));
    assert!(cfg.stacks.contains(&StackKind::FlutterDart));
    assert!(cfg.stacks.contains(&StackKind::ExpoReactNative));
    assert!(cfg.tools.contains(&ToolKind::Biome));
    assert!(cfg.tools.contains(&ToolKind::Ruff));
    assert!(cfg.tools.contains(&ToolKind::Roborazzi));
    assert!(cfg.tools.contains(&ToolKind::DartAnalyze));
    Ok(())
}

#[test]
fn detects_monorepo_subrepos_even_when_root_has_manifest() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();

    write_file(
        &root.join("package.json"),
        r#"{"name":"monorepo","private":true,"devDependencies":{"turbo":"2.0.0","eslint":"9.0.0"}}"#,
    )?;
    write_file(&root.join("tsconfig.base.json"), "{}")?;
    write_file(&root.join("apps/web/package.json"), r#"{"dependencies":{"react":"19.0.0"}}"#)?;
    write_file(&root.join("apps/web/tsconfig.json"), "{}")?;
    write_file(&root.join("services/ml/pyproject.toml"), "[tool.pytest.ini_options]\n")?;

    let det = detect_workspace(root)?;
    assert!(det.is_multi_repo);
    assert_eq!(det.repos.len(), 3);
    let paths: Vec<&str> = det.repos.iter().map(|r| r.rel_path.as_str()).collect();
    assert!(paths.contains(&"."));
    assert!(paths.contains(&"apps/web"));
    assert!(paths.contains(&"services/ml"));

    let mut cfg = AnvilConfig::default();
    det.apply_to_config(&mut cfg);
    assert!(cfg.stacks.contains(&StackKind::React));
    assert!(cfg.stacks.contains(&StackKind::Python));
    assert!(cfg.subrepos.iter().any(|s| s.path == "apps/web"));
    assert!(cfg.subrepos.iter().any(|s| s.path == "services/ml"));
    Ok(())
}

#[test]
fn detects_vue_and_svelte_stacks_and_vue_tsc() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();

    write_file(
        &root.join("vue-app/package.json"),
        r#"{"dependencies":{"vue":"3.5.0"},"devDependencies":{"vue-tsc":"2.1.0"}}"#,
    )?;
    write_file(&root.join("vue-app/tsconfig.json"), "{}")?;

    write_file(
        &root.join("svelte-app/package.json"),
        r#"{"dependencies":{"svelte":"5.0.0","@sveltejs/kit":"2.0.0"}}"#,
    )?;

    let det = detect_workspace(root)?;
    assert!(det.is_multi_repo);
    let vue_repo = det.repos.iter().find(|r| r.rel_path == "vue-app").expect("vue repo");
    assert!(vue_repo.stacks.contains(&StackKind::Vue));
    assert!(vue_repo.tools.contains(&ToolKind::VueTsc));

    let svelte_repo = det.repos.iter().find(|r| r.rel_path == "svelte-app").expect("svelte repo");
    assert!(svelte_repo.stacks.contains(&StackKind::Svelte));
    Ok(())
}

#[test]
fn detects_godot_stack_tools_and_allowlist() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();

    write_file(&root.join("project.godot"), "config_version=5\n")?;
    write_file(&root.join(".gdlintrc.yaml"), "max-line-length: 100\n")?;
    fs::create_dir_all(root.join("addons/gut"))?;
    fs::create_dir_all(root.join("addons/gdUnit4"))?;

    let det = detect_workspace(root)?;
    let mut cfg = AnvilConfig::default();
    det.apply_to_config(&mut cfg);
    assert!(cfg.stacks.contains(&StackKind::Godot));
    assert!(cfg.tools.contains(&ToolKind::Godot));
    assert!(cfg.tools.contains(&ToolKind::GdLint));
    assert!(cfg.tools.contains(&ToolKind::Gut));
    assert!(cfg.tools.contains(&ToolKind::GdUnit4));
    assert!(cfg.root_allowlist.iter().any(|x| x == "project.godot"));
    Ok(())
}

#[test]
fn skips_gitignored_child_repositories() -> Result<()> {
    let tmp = TempDir::new()?;
    let root = tmp.path();

    write_file(&root.join("Cargo.toml"), "[package]\nname = \"root\"\nversion = \"0.1.0\"\n")?;
    write_file(&root.join(".gitignore"), "/target/\n/test/\n")?;
    write_file(
        &root.join("test/sandbox/package.json"),
        r#"{"name":"sandbox","type":"module","scripts":{"test":"node --test"}}"#,
    )?;

    let det = detect_workspace(root)?;
    assert!(!det.is_multi_repo);
    assert_eq!(det.repos.len(), 1);
    assert_eq!(det.repos[0].rel_path, ".");

    let mut cfg = AnvilConfig::default();
    det.apply_to_config(&mut cfg);
    assert!(cfg.stacks.contains(&StackKind::Rust));
    assert!(!cfg.stacks.contains(&StackKind::TypeScript));

    let mut existing = AnvilConfig {
        subrepos: vec![anvil_core::config::SubrepoConfig {
            name: "sandbox".to_owned(),
            path: "test/sandbox".to_owned(),
            stacks: vec![],
            tools: vec![],
            sonar_enabled: true,
        }],
        ..AnvilConfig::default()
    };
    let det_multi = anvil_core::stack_detector::WorkspaceDetection {
        is_multi_repo: true,
        repos: vec![anvil_core::stack_detector::DetectedRepo {
            name: "sandbox".to_owned(),
            rel_path: "test/sandbox".to_owned(),
            stacks: vec![StackKind::TypeScript],
            tools: vec![],
            has_git: false,
        }],
    };
    det_multi.merge_into_config(&mut existing);
    assert!(existing.subrepos[0].sonar_enabled);
    Ok(())
}

/// A Vite app scaffolded after `anvil init` (the saved config knows no stack): loading the config
/// still allows what Vite keeps at the root, without writing it into `root_allowlist`.
#[test]
fn a_framework_added_after_init_gets_its_root_files_at_load_time() -> Result<()> {
    let dir = TempDir::new()?;
    let root = dir.path();
    AnvilConfig::default().save(root)?;
    write_file(
        &root.join("package.json"),
        r#"{"name":"app","devDependencies":{"vite":"^6","typescript":"^5"}}"#,
    )?;
    write_file(&root.join("vite.config.ts"), "export default {}\n")?;
    write_file(&root.join("tsconfig.json"), "{}\n")?;

    let cfg = AnvilConfig::load(root)?;
    for needed in ["package.json", "vite.config.*", "index.html", "tsconfig.*.json"] {
        assert!(cfg.detected_root_entries.0.iter().any(|e| e == needed), "{needed}: {cfg:?}");
    }
    assert!(!cfg.root_allowlist.iter().any(|e| e == "index.html"), "nothing is persisted");
    cfg.save(root)?;
    let saved = fs::read_to_string(AnvilConfig::path(root))?;
    assert!(!saved.contains("vite.config"), "{saved}");
    Ok(())
}

#[test]
fn stack_root_entries_cover_framework_configs() {
    let vite = anvil_core::stack_detector::stack_root_entries(&[StackKind::Vite]);
    for needed in
        ["package.json", "package-lock.json", "tsconfig.json", "vite.config.*", "index.html"]
    {
        assert!(vite.iter().any(|e| e == needed), "{needed}: {vite:?}");
    }
    assert!(anvil_core::stack_detector::stack_root_entries(&[]).is_empty());
}
