//! Creating bundles and concepts, and keeping `index.md` and `log.md` current.

use std::fs;
use std::path::{Path, PathBuf};

use anvil_core::fs_util::atomic_write;
use anvil_graph::model::CodeGraph;
use anyhow::{Context, Result, bail};

use crate::bundle::Bundle;
use crate::frontmatter::Document;
use crate::lang::DocsLanguage;
use crate::markdown_edit::{LOG_HEADING, LogKind, add_log_entry, log_bullet};
use crate::meta::Stamp;
use crate::paths::PathMatcher;
use crate::yaml::{self, Mapping, Yaml};
use crate::{
    KEY_PATHS, KEY_SYNCED_COMMIT, KEY_SYNCED_DIGEST, OKF_VERSION, drift, index, lang, now_rfc3339,
    outline, producer, sources, today,
};

/// What to write for a new module concept.
#[derive(Debug, Clone, Default)]
pub struct NewConcept {
    /// Module path inside the bundle, e.g. `orders` or `anvil-core/config`.
    pub module: String,
    /// Repo-relative globs of the code the concept documents.
    pub paths: Vec<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    /// Bullets for the Responsibilities section (for example the layers of a module).
    pub responsibilities: Vec<String>,
}

/// Validates a module path and returns it normalised (forward slashes, no empty segments).
pub fn normalize_module(module: &str) -> Result<String> {
    let cleaned = module.trim().replace('\\', "/");
    let segments: Vec<&str> = cleaned.split('/').filter(|s| !s.is_empty()).collect();
    if segments.is_empty() {
        bail!("module name is empty");
    }
    for seg in &segments {
        let ok = seg.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
        if !ok || seg.starts_with('.') {
            bail!("invalid module segment `{seg}` (use letters, digits, `-`, `_`, `.`)");
        }
    }
    Ok(segments.join("/"))
}

/// Writes `text` unless the file exists; returns whether it was created.
fn write_new(path: &Path, text: &str) -> Result<bool> {
    if path.exists() {
        return Ok(false);
    }
    atomic_write(path, text.as_bytes())?;
    Ok(true)
}

/// Creates the bundle directory with its `index.md` and `log.md`; existing files are kept. Returns
/// the files that were created.
pub fn init_bundle(bundle: &Bundle) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(&bundle.dir)
        .with_context(|| format!("cannot create {}", bundle.dir.display()))?;
    let index = format!("---\nokf_version: \"{OKF_VERSION}\"\n---\n");
    let mut created = Vec::new();
    if write_new(&bundle.index_path(), &index)? {
        created.push(bundle.index_path());
    }
    if write_new(&bundle.log_path(), &format!("{LOG_HEADING}\n"))? {
        created.push(bundle.log_path());
        let message = lang::log_initialised(lang::for_bundle(bundle));
        append_log(bundle, LogKind::Initialization, message)?;
    }
    Ok(created)
}

/// Adds a dated `* **<kind>**: <message>` entry to the bundle `log.md`.
pub fn append_log(bundle: &Bundle, kind: LogKind, message: &str) -> Result<()> {
    let path = bundle.log_path();
    let current = fs::read_to_string(&path).unwrap_or_else(|_| format!("{LOG_HEADING}\n"));
    let updated = add_log_entry(&current, &today(), &log_bullet(kind, message));
    if updated == current {
        return Ok(());
    }
    atomic_write(&path, updated.as_bytes())
}

fn frontmatter(
    spec: &NewConcept,
    title: &str,
    description: &str,
    root: &Path,
    dir: &Path,
) -> Mapping {
    let mut meta = Mapping::new();
    let mut put = |key: &str, value: Yaml| yaml::set(&mut meta, key, value);
    put("type", yaml::string("Code Module"));
    put("title", yaml::string(title));
    put("description", yaml::string(description));
    put("status", yaml::string("draft"));
    put("generated", Stamp { by: producer(), at: now_rfc3339() }.to_value());
    let mut sourced = Document::new(Mapping::new(), String::new());
    sourced.merge_code_sources(&sources::code_sources(root, dir, &spec.paths));
    if let Some(value) = sourced.field("sources") {
        put("sources", value.clone());
    }
    put(KEY_PATHS, Yaml::Array(spec.paths.iter().map(yaml::string).collect()));
    let (commit, digest) = drift::sync_state(root, &spec.paths);
    if let Some(commit) = commit {
        put(KEY_SYNCED_COMMIT, yaml::string(commit));
    }
    if let Some(digest) = digest {
        put(KEY_SYNCED_DIGEST, yaml::string(digest));
    }
    meta
}

/// The body of a new concept: OKF-style top-level sections in `lang`, the title stays in the
/// frontmatter.
fn body(spec: &NewConcept, outline_inner: &str, lang: DocsLanguage) -> String {
    let [purpose_h, resp_h, api_h, inv_h, dep_h, rel_h] = lang::sections(lang);
    let [purpose_hint, resp_hint, inv_hint, dep_hint, rel_hint] = lang::hints(lang);
    let responsibilities = if spec.responsibilities.is_empty() {
        format!("{resp_hint}\n")
    } else {
        spec.responsibilities.iter().map(|r| format!("- {r}\n")).collect()
    };
    let purpose = spec.description.as_deref().unwrap_or(purpose_hint);
    let block = outline::block(outline_inner);
    format!(
        "\n# {purpose_h}\n\n{purpose}\n\n# {resp_h}\n\n{responsibilities}\n# {api_h}\n\n{block}\n\n\
         # {inv_h}\n\n{inv_hint}\n\n# {dep_h}\n\n{dep_hint}\n\n# {rel_h}\n\n{rel_hint}\n"
    )
}

/// Creates `<module>/overview.md` in `bundle` (in the repository's docs language), regenerates the
/// bundle's `index.md` files, and logs it. Fails when the concept already exists. Returns the absolute path of the new file.
pub fn create_concept(
    root: &Path,
    bundle: &Bundle,
    spec: &NewConcept,
    graph: Option<&CodeGraph>,
) -> Result<PathBuf> {
    let module = normalize_module(&spec.module)?;
    if spec.paths.is_empty() {
        bail!("at least one code path glob is required (--paths)");
    }
    let matcher = PathMatcher::new(&spec.paths)?;
    let file = bundle.dir.join(&module).join("overview.md");
    if file.exists() {
        bail!("concept `{}/{module}` already exists ({})", bundle.project, file.display());
    }
    init_bundle(bundle)?;
    let leaf = module.rsplit('/').next().unwrap_or(&module);
    let title = spec.title.clone().unwrap_or_else(|| leaf.to_owned());
    let lang = lang::for_repo(root);
    let description = spec.description.clone().unwrap_or_else(|| lang::overview_of(lang, &module));
    let inner = graph.map_or_else(
        || lang::no_graph_hint(lang).to_owned(),
        |g| outline::render_in(g, &matcher, lang),
    );
    let meta = frontmatter(spec, &title, &description, root, &bundle.dir.join(&module));
    let doc = Document::new(meta, body(spec, &inner, lang));
    atomic_write(&file, doc.render().as_bytes())?;
    index::reindex(&bundle.dir)?;
    let link = format!("{module}/overview.md");
    append_log(bundle, LogKind::Creation, &lang::log_created(lang, &module, &link))?;
    Ok(file)
}
