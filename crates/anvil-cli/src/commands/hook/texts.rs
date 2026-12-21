//! User-facing `Stop` texts in the user's language.

use anvil_core::locale::Lang;
use anvil_docs::followup::DocsFollowup;

/// How far the pending change reaches.
pub fn impact(lang: Lang, files: usize, tests: usize) -> String {
    match lang {
        Lang::En => format!("This change reaches {files} file(s) and {tests} related test(s)."),
        Lang::Es => format!("El cambio alcanza {files} archivo(s) y {tests} test(s) relacionados."),
    }
}

pub fn ui_changed(lang: Lang) -> String {
    lang.pick(
        "UI files changed; check them with `anvil qa`.",
        "Cambiaron archivos de interfaz; revísalos con `anvil qa`.",
    )
    .to_owned()
}

/// The breaker is open, in `subrepo` when given.
pub fn circuit_open(lang: Lang, subrepo: Option<&str>) -> String {
    match (lang, subrepo) {
        (Lang::En, None) => "The circuit breaker is open after repeated identical failures; a person should look before work continues (`anvil circuit status`).".to_owned(),
        (Lang::En, Some(sub)) => format!("The circuit breaker is open in `{sub}` after repeated identical failures; a person should look before work continues (`anvil circuit status`)."),
        (Lang::Es, None) => "El circuit breaker está abierto tras fallos idénticos repetidos; una persona debe revisarlo antes de seguir (`anvil circuit status`).".to_owned(),
        (Lang::Es, Some(sub)) => format!("El circuit breaker está abierto en `{sub}` tras fallos idénticos repetidos; una persona debe revisarlo antes de seguir (`anvil circuit status`)."),
    }
}

/// Tier 0 found errors in the changed files, in `subrepo` when given.
pub fn gate_failed(lang: Lang, subrepo: Option<&str>, errors: &[String]) -> String {
    let count = errors.len();
    let list = errors.join("; ");
    let place = subrepo.map(|sub| format!(" (`{sub}`)")).unwrap_or_default();
    match lang {
        Lang::En => format!("Tier 0 check failed{place}, {count} error(s): {list}"),
        Lang::Es => format!("El check Tier 0 falló{place}, {count} error(es): {list}"),
    }
}

/// The turn ends with findings the agent did not fix in the holds it had.
pub fn gate_gave_up(lang: Lang, subrepo: Option<&str>, errors: &[String]) -> String {
    let count = errors.len();
    let list = errors.join("; ");
    let place = subrepo.map(|sub| format!(" (`{sub}`)")).unwrap_or_default();
    match lang {
        Lang::En => format!(
            "The turn ended with {count} Tier 0 error(s) unresolved{place} after several attempts; a person should look: {list}"
        ),
        Lang::Es => format!(
            "El turno terminó con {count} error(es) Tier 0 sin resolver{place} tras varios intentos; conviene que lo revise una persona: {list}"
        ),
    }
}

/// Git failed, so nothing is known about this turn's changes.
pub fn gates_did_not_run(lang: Lang, error: &str) -> String {
    match lang {
        Lang::En => format!(
            "Git could not list this turn's changes, so the Stop checks did not run ({error}). Run `anvil check` once it works."
        ),
        Lang::Es => format!(
            "Git no pudo listar los cambios de este turno, así que las comprobaciones de Stop no corrieron ({error}). Ejecuta `anvil check` cuando funcione."
        ),
    }
}

/// Promoted rules that cannot be read or compiled.
pub fn broken_rules(lang: Lang, broken: &[String]) -> String {
    let list = broken.join("; ");
    match lang {
        Lang::En => format!("{} ratchet rule(s) are not enforced: {list}", broken.len()),
        Lang::Es => format!("{} regla(s) de ratchet no se están aplicando: {list}", broken.len()),
    }
}

/// The active task was never closed or checkpointed.
pub fn task_in_progress(lang: Lang, id: &str) -> String {
    match lang {
        Lang::En => format!(
            "Task {id} is still in progress. Close it with MCP `task_done` / `anvil tasks done {id} \"<summary>\"`, or mark it blocked with `task_update` (`status=\"blocked\"`) / `anvil tasks update {id} \"<progress>\" --status blocked --next \"...\"`."
        ),
        Lang::Es => format!(
            "La tarea {id} sigue en curso. Ciérrala con MCP `task_done` / `anvil tasks done {id} \"<resumen>\"`, o márcala bloqueada con `task_update` (`status=\"blocked\"`) / `anvil tasks update {id} \"<avance>\" --status blocked --next \"...\"`."
        ),
    }
}

/// Substantive edits need a task decision; `last` is the latest task's id and request.
pub fn curation_prompt(lang: Lang, file_count: usize, last: Option<(&str, &str)>) -> String {
    match lang {
        Lang::En => {
            let reuse = last
                .map(|(id, request)| format!(" (2) If it continues `{id}` (\"{request}\"), append to it with MCP `task_done` / `anvil tasks done {id} \"<summary>\"`."))
                .unwrap_or_default();
            format!(
                "Edits across {file_count} file(s) need a task decision (never copy the user's chat as the title): (1) a real feature, refactor or fix -> MCP `task_record` or `anvil tasks record \"<Clean Engineering Title>\" \"<summary>\"`.{reuse} (3) a minor tweak or chore -> MCP `task_skip` or `anvil tasks skip \"<reason>\"`."
            )
        }
        Lang::Es => {
            let reuse = last
                .map(|(id, request)| format!(" (2) Si continúa `{id}` (\"{request}\"), agrégalo con MCP `task_done` / `anvil tasks done {id} \"<resumen>\"`."))
                .unwrap_or_default();
            format!(
                "Los cambios en {file_count} archivo(s) necesitan una decisión de tarea (nunca copies el chat del usuario como título): (1) una funcionalidad, refactor o corrección real -> MCP `task_record` o `anvil tasks record \"<Título técnico claro>\" \"<resumen>\"`.{reuse} (3) un ajuste menor -> MCP `task_skip` o `anvil tasks skip \"<motivo>\"`."
            )
        }
    }
}

/// Large changes nobody documented, in `subrepo` when given.
pub fn docs_missing(lang: Lang, subrepo: Option<&str>, missing: &DocsFollowup) -> String {
    let place = subrepo.map(|sub| format!(" (`{sub}`)")).unwrap_or_default();
    let mut text = match lang {
        Lang::En => {
            format!("This work is not documented yet{place}. Write it now, before finishing:")
        }
        Lang::Es => {
            format!(
                "Este trabajo aún no está documentado{place}. Documéntalo ahora, antes de terminar:"
            )
        }
    };
    let mut item = |line: String| {
        text.push_str("\n- ");
        text.push_str(&line);
    };
    if missing.no_bundle {
        item(match lang {
            Lang::En if missing.create.is_empty() => "The repository has no living docs: run `anvil docs init` and `anvil docs scaffold`, then write the concepts of the modules you changed.".to_owned(),
            Lang::En => "The repository has no living docs: run `anvil docs init` first.".to_owned(),
            Lang::Es if missing.create.is_empty() => "El repositorio no tiene documentación viva: ejecuta `anvil docs init` y `anvil docs scaffold`, y escribe los conceptos de los módulos que cambiaste.".to_owned(),
            Lang::Es => "El repositorio no tiene documentación viva: ejecuta primero `anvil docs init`.".to_owned(),
        });
    }
    for module in &missing.create {
        let (name, lines, key) = (&module.module, module.changed_lines, module.key());
        let create = module.create_command();
        item(match lang {
            Lang::En => format!(
                "`{name}` ({lines} lines, no document): `{create}`, replace every hint with real text about the code, then `anvil docs refresh {key}`."
            ),
            Lang::Es => format!(
                "`{name}` ({lines} líneas, sin documento): `{create}`, sustituye cada indicación por texto real sobre el código y ejecuta `anvil docs refresh {key}`."
            ),
        });
    }
    for key in &missing.fill {
        item(match lang {
            Lang::En => format!(
                "`{key}` still has template hints: replace them with real text about the code, then run `anvil docs refresh {key}`."
            ),
            Lang::Es => format!(
                "`{key}` conserva indicaciones de la plantilla: sustitúyelas por texto real sobre el código y ejecuta `anvil docs refresh {key}`."
            ),
        });
    }
    for key in &missing.refresh {
        item(match lang {
            Lang::En => format!(
                "`{key}` documents code that changed a lot: correct its text, then run `anvil docs refresh {key}`."
            ),
            Lang::Es => format!(
                "`{key}` documenta código que cambió mucho: corrige su texto y ejecuta `anvil docs refresh {key}`."
            ),
        });
    }
    text.push_str(lang.pick(
        "\nIf one of these does not deserve a document, say why in your reply and finish; it is asked once.",
        "\nSi algo de esto no merece documento, di por qué en tu respuesta y termina; solo se pide una vez.",
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_and_english_differ_and_keep_the_numbers() {
        let es = impact(Lang::Es, 110, 33);
        let en = impact(Lang::En, 110, 33);
        assert!(es.contains("110 archivo(s)") && es.contains("33 test(s)"));
        assert!(en.contains("110 file(s)") && en.contains("33 related test(s)"));
    }

    #[test]
    fn task_text_names_the_task_in_both_languages() {
        assert!(task_in_progress(Lang::Es, "T-7").starts_with("La tarea T-7 sigue en curso"));
        assert!(task_in_progress(Lang::En, "T-7").starts_with("Task T-7 is still in progress"));
        assert!(
            gate_failed(Lang::Es, Some("api"), &["a".to_owned()])
                .contains("(`api`), 1 error(es): a")
        );
    }
}
