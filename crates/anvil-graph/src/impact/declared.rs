//! Whether a project says it uses a tool, which decides what a missing one means: a declared tool
//! that is not installed leaves the change unverified, an unused one owes nothing.

use std::fs;
use std::path::Path;

use anvil_core::traits::{CompressedOutput, SkipReason};

const PYTHON_MANIFESTS: &[&str] = &[
    "pyproject.toml",
    "setup.cfg",
    "setup.py",
    "tox.ini",
    "Pipfile",
    "requirements.txt",
    "requirements-dev.txt",
    "dev-requirements.txt",
];

/// The skip for a tool this machine lacks: owed when the project declares it.
pub(super) fn missing(tool: &str, declared: bool, install_hint: &str) -> CompressedOutput {
    if declared {
        let why = format!("the project uses it but it is not installed; {install_hint}");
        CompressedOutput::skipped(tool, &why, SkipReason::ToolMissing)
    } else {
        CompressedOutput::skipped(
            tool,
            "not found, and the project does not declare it",
            SkipReason::NotConfigured,
        )
    }
}

/// `package.json` of the package or of the repository root names one of `packages`.
pub(super) fn in_package_json(dirs: &[&Path], packages: &[&str]) -> bool {
    dirs.iter().any(|dir| {
        let quoted: Vec<String> = packages.iter().map(|p| format!("\"{p}\"")).collect();
        file_mentions(&dir.join("package.json"), &quoted)
    })
}

/// `composer.json` names one of `tools`, whatever its vendor (`larastan/larastan`).
pub(super) fn in_composer_json(dir: &Path, tools: &[&str]) -> bool {
    file_mentions(&dir.join("composer.json"), tools)
}

/// Python tool `name` has its own config file (`own_files`) or is named in a manifest.
pub(super) fn in_python_project(dir: &Path, own_files: &[&str], names: &[&str]) -> bool {
    own_files.iter().any(|f| dir.join(f).is_file())
        || PYTHON_MANIFESTS.iter().any(|f| file_mentions(&dir.join(f), names))
}

fn file_mentions<S: AsRef<str>>(path: &Path, words: &[S]) -> bool {
    fs::read_to_string(path).is_ok_and(|text| words.iter().any(|w| text.contains(w.as_ref())))
}
