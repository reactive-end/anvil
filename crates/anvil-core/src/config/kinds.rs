//! Adapter targets, stacks, and tools a repository can declare.

use super::*;

/// Target AI coding assistants whose adapter files are synchronized by `anvil init` / `anvil sync`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdapterTarget {
    #[default]
    All,
    Antigravity,
    Claude,
    Cursor,
    Windsurf,
    Codex,
}

impl AdapterTarget {
    /// Parses CLI `--adapter` values (`auto` returns `Ok(None)`).
    pub fn parse_cli(raw: &str) -> Result<Option<Self>> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" | "" => Ok(None),
            "all" | "both" => Ok(Some(Self::All)),
            "antigravity" | "agy" => Ok(Some(Self::Antigravity)),
            "claude" | "claude_code" | "claude-code" => Ok(Some(Self::Claude)),
            "cursor" => Ok(Some(Self::Cursor)),
            "windsurf" => Ok(Some(Self::Windsurf)),
            "codex" => Ok(Some(Self::Codex)),
            other => bail!(
                "unsupported adapter target `{other}` (expected auto|all|antigravity|claude|cursor|windsurf|codex)"
            ),
        }
    }

    /// The config and `--adapter` spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Antigravity => "antigravity",
            Self::Claude => "claude",
            Self::Cursor => "cursor",
            Self::Windsurf => "windsurf",
            Self::Codex => "codex",
        }
    }

    pub fn includes_antigravity(self) -> bool {
        matches!(self, Self::All | Self::Antigravity)
    }

    pub fn includes_claude(self) -> bool {
        matches!(self, Self::All | Self::Claude)
    }

    pub fn includes_cursor(self) -> bool {
        matches!(self, Self::Cursor)
    }

    pub fn includes_windsurf(self) -> bool {
        matches!(self, Self::Windsurf)
    }

    pub fn includes_codex(self) -> bool {
        matches!(self, Self::Codex)
    }
}

/// Supported project technology stacks detected in target repositories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackKind {
    React,
    Vue,
    Svelte,
    Vite,
    NextJs,
    Astro,
    Angular,
    NestJs,
    ExpoReactNative,
    TypeScript,
    Python,
    KotlinAndroid,
    FlutterDart,
    Rust,
    Php,
    Laravel,
    Godot,
}

/// Supported linters, typecheckers, and QA tools detected in a repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    Eslint,
    Biome,
    Ruff,
    Tsc,
    VueTsc,
    Pyright,
    Mypy,
    Ktlint,
    Detekt,
    DartAnalyze,
    Vitest,
    Jest,
    Pytest,
    Roborazzi,
    SonarQube,
    Cargo,
    Gradle,
    Composer,
    PhpStan,
    Psalm,
    Pint,
    PhpCsFixer,
    PhpUnit,
    Pest,
    Godot,
    GdLint,
    GdUnit4,
    Gut,
}
