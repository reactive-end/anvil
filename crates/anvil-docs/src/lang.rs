//! The language of the text Anvil writes into the docs (`docs.language`): the repository's setting,
//! else the user's (`~/.anvil/config.json`), else English. Section headings, hints, default
//! descriptions, and log messages follow it; OKF's machine-read tokens never change.

use std::path::Path;

use anvil_core::config::AnvilConfig;
pub use anvil_core::config::docs::DocsLanguage;
use anvil_core::user_config::UserConfig;

use crate::bundle::Bundle;

/// Where the effective language was set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageSource {
    Repository,
    User,
    Default,
}

/// The effective language of the docs of the repository at `root`, and where it was set.
pub fn resolve(root: &Path) -> (DocsLanguage, LanguageSource) {
    if let Some(lang) = AnvilConfig::load_or_default(root).ok().and_then(|c| c.docs.language) {
        return (lang, LanguageSource::Repository);
    }
    if let Some(lang) = UserConfig::load().ok().and_then(|u| u.docs.language) {
        return (lang, LanguageSource::User);
    }
    (DocsLanguage::default(), LanguageSource::Default)
}

/// The effective language of the repository at `root`.
pub fn for_repo(root: &Path) -> DocsLanguage {
    resolve(root).0
}

/// The effective language of the repository `bundle` lives in (`<root>/.harness/docs/<project>`).
pub fn for_bundle(bundle: &Bundle) -> DocsLanguage {
    let root = bundle.dir.parent().and_then(Path::parent).and_then(Path::parent);
    root.map_or_else(DocsLanguage::default, for_repo)
}

/// Headings of a module concept, in order: purpose, responsibilities, public interface,
/// invariants, dependencies, related.
pub fn sections(lang: DocsLanguage) -> [&'static str; 6] {
    match lang {
        DocsLanguage::En => [
            "Purpose",
            "Responsibilities",
            "Public interface",
            "Invariants",
            "Dependencies",
            "Related",
        ],
        DocsLanguage::Es => [
            "Propósito",
            "Responsabilidades",
            "Interfaz pública",
            "Invariantes",
            "Dependencias",
            "Relacionados",
        ],
    }
}

/// Hints of the sections an author fills: purpose, responsibilities, invariants, dependencies,
/// related.
pub fn hints(lang: DocsLanguage) -> [&'static str; 5] {
    match lang {
        DocsLanguage::En => [
            "_Why this module exists, in a few sentences._",
            "_What this module is responsible for, and what it is not._",
            "_What must always hold, and what callers rely on._",
            "_What this module needs from the rest of the system, and why._",
            "_Neighbouring modules and concepts, as links._",
        ],
        DocsLanguage::Es => [
            "_Por qué existe este módulo, en pocas frases._",
            "_De qué es responsable este módulo y de qué no._",
            "_Qué debe cumplirse siempre y en qué confían quienes lo usan._",
            "_Qué necesita este módulo del resto del sistema, y por qué._",
            "_Módulos y conceptos vecinos, como enlaces._",
        ],
    }
}

/// Outline text while no code graph exists.
pub fn no_graph_hint(lang: DocsLanguage) -> &'static str {
    match lang {
        DocsLanguage::En => {
            "_No code graph yet: run `anvil graph build`, then `anvil docs refresh`._\n"
        }
        DocsLanguage::Es => {
            "_Aún no hay grafo de código: ejecuta `anvil graph build` y luego `anvil docs refresh`._\n"
        }
    }
}

/// Outline text when the code paths export nothing.
pub fn no_symbols(lang: DocsLanguage) -> &'static str {
    match lang {
        DocsLanguage::En => "_No exported symbols found._\n",
        DocsLanguage::Es => "_No se encontraron símbolos exportados._\n",
    }
}

/// Last outline line when symbols were left out.
pub fn more_symbols(lang: DocsLanguage, count: usize) -> String {
    match lang {
        DocsLanguage::En => format!("- ... and {count} more exported symbols\n"),
        DocsLanguage::Es => format!("- ... y {count} símbolos exportados más\n"),
    }
}

/// Description of a concept created without one.
pub fn overview_of(lang: DocsLanguage, module: &str) -> String {
    match lang {
        DocsLanguage::En => format!("Overview of the `{module}` module."),
        DocsLanguage::Es => format!("Resumen del módulo `{module}`."),
    }
}

/// Description of a scaffolded concept, until an author writes one.
pub fn scaffold_summary(
    lang: DocsLanguage,
    files: usize,
    exported: usize,
    layers: &[&str],
) -> String {
    let mut text = match lang {
        DocsLanguage::En => format!("{files} source files, {exported} exported symbols."),
        DocsLanguage::Es => format!("{files} archivos fuente, {exported} símbolos exportados."),
    };
    if !layers.is_empty() {
        let word = if lang == DocsLanguage::Es { "Capas" } else { "Layers" };
        text.push_str(&format!(" {word}: {}.", layers.join(", ")));
    }
    text
}

/// A responsibility bullet for a layer directory of a scaffolded module.
pub fn layer(lang: DocsLanguage, name: &str, files: usize) -> String {
    match lang {
        DocsLanguage::En => format!("`{name}/` layer ({files} files)"),
        DocsLanguage::Es => format!("capa `{name}/` ({files} archivos)"),
    }
}

/// Log message of a new bundle.
pub fn log_initialised(lang: DocsLanguage) -> &'static str {
    match lang {
        DocsLanguage::En => "Initialised the bundle.",
        DocsLanguage::Es => "Se inicializó el bundle.",
    }
}

/// Log message of a new concept.
pub fn log_created(lang: DocsLanguage, module: &str, link: &str) -> String {
    match lang {
        DocsLanguage::En => format!("Created [{module}]({link})."),
        DocsLanguage::Es => format!("Se creó [{module}]({link})."),
    }
}

/// Log message of a refresh.
pub fn log_refreshed(lang: DocsLanguage, key: &str, link: &str) -> String {
    match lang {
        DocsLanguage::En => format!("Refreshed [{key}]({link})."),
        DocsLanguage::Es => format!("Se actualizó [{key}]({link})."),
    }
}

/// Log message of a human verification.
pub fn log_verified(lang: DocsLanguage, key: &str, link: &str, by: &str) -> String {
    match lang {
        DocsLanguage::En => format!("Verified [{key}]({link}) by {by}."),
        DocsLanguage::Es => format!("[{key}]({link}) verificado por {by}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_placeholders_and_language_names_parse() {
        let es = DocsLanguage::Es;
        assert_eq!(
            scaffold_summary(es, 3, 7, &["domain"]),
            "3 archivos fuente, 7 símbolos exportados. Capas: domain."
        );
        assert_eq!(layer(es, "domain", 2), "capa `domain/` (2 archivos)");
        assert_eq!(sections(es)[2], "Interfaz pública");
        assert_eq!("español".parse::<DocsLanguage>().ok(), Some(es));
        assert_eq!("EN".parse::<DocsLanguage>().ok(), Some(DocsLanguage::En));
        assert!("fr".parse::<DocsLanguage>().is_err());
    }
}
