# Revisión T-092 — cumplimiento de las pautas de agente

Fecha: 2026-11-29 · Rama: `develop` (HEAD `cecff69`, v0.5.0)

Alcance: lo que una sesión de Claude Code recibe (CLAUDE.md, skills, instrucciones MCP) y lo que los hooks hacen por ella. Se revisaron tres pautas: que la memoria llegue al agente sin que el usuario la pida, que las búsquedas vayan grafo → docs → grep (grep al final) y que funcionen los guards que nombra CLAUDE.md.

Evidencia: `crates/anvil-cli/tests/agent_guidelines_e2e.rs`, con 16 pruebas end-to-end en la revisión inicial y 19 tras las correcciones. Cada una ejecuta el binario `anvil` con payloads de Claude Code sobre un repo temporal creado con `anvil init`. Se completó con lectura del código y del entorno local.

**Estado actual:** los hallazgos H1–H13 están corregidos (tareas T-093 a T-096; detalle en [Correcciones aplicadas](#correcciones-aplicadas)) y la suite pasa entera:

```
cargo test -p anvil-cli --test agent_guidelines_e2e
test result: ok. 19 passed; 0 failed; finished in 3.44s
```

Resultado de la revisión inicial, antes de corregir:

```
cargo test -p anvil-cli --test agent_guidelines_e2e --no-fail-fast
test result: FAILED. 9 passed; 7 failed; finished in 4.72s
```

Las 7 pruebas que fallaban describían el comportamiento esperado. Cada fallo se comprobó: era un hueco real, no un error de montaje (la precondición y el control positivo pasaban).

## Matriz por pauta

| Pauta | Mecanismo | Prueba | Estado |
| --- | --- | --- | --- |
| Hooks conectados | `init` registra SessionStart, UserPromptSubmit, PreToolUse `*`, PostToolUse `*`, Stop y `.mcp.json` | `init_routes_every_session_and_tool_event_through_the_anvil_hooks` | PASA |
| CLAUDE.md declara el orden de búsqueda | plantilla: "Lookup order: graph -> docs -> code", "`grep` last" | `the_synced_claude_md_and_skills_carry_the_lookup_order` | PASA (repo nuevo) |
| El repo usa las pautas que publica | CLAUDE.md, AGENTS.md, `.claude/skills` y `.agents/skills` iguales a `templates/` | `this_repository_runs_the_guidelines_it_ships` | PASA (fallaba: H4, H13) |
| `doctor` detecta la deriva | `check_adapters` + `sync::outdated_files` | `doctor_reports_synced_files_that_drifted_from_the_templates` | PASA (fallaba: H5) |
| SessionStart avisa de la deriva | `append_session_sync_drift` | `session_start_warns_when_the_instructions_are_out_of_date` | PASA (nueva, H5) |
| `sync` repara la deriva | `sync_managed_doc`, skills embebidas | `sync_restores_a_drifted_block_and_a_missing_skill` | PASA |
| Memoria al iniciar la sesión | SessionStart `[anvil-memory]` (450 tokens, todos los tipos) | `session_start_hands_every_kind_of_memory_to_the_model` | PASA |
| Saber abrir esas memorias | id/topic_key + `mem_get` | `session_start_says_how_to_open_the_memories_it_lists` | PASA (fallaba: H7) |
| Memoria del archivo que se abre | memorias con `--files` | `reading_a_file_brings_up_the_memories_linked_to_it` | PASA (fallaba: H3) |
| Memoria relevante al prompt (configuración por defecto) | prompt assist `memory` | `a_prompt_recalls_a_matching_memory_older_than_the_session_window` | PASA (fallaba: H2) |
| Memoria relevante al prompt (modo `context`) | prompt assist `context` | `prompt_context_mode_recalls_the_matching_memory` | PASA |
| CLAUDE.md pide consultar memoria antes de trabajar | ciclo de tarea "Analyze -> …" | `claude_md_starts_every_task_with_a_memory_lookup` | PASA (fallaba: H8) |
| `mem_search` con coincidencia parcial | FTS5 | `mem_search_finds_a_memory_that_shares_only_some_of_the_query_words` | PASA |
| Cerrar una tarea deja registro del trabajo | `task_memory::record_closed_task` | `closing_a_task_records_the_work_and_brings_it_up_later` | PASA (nueva) |
| El primer grep del turno se responde con el grafo | `search_guard` (enforce) | `a_turn_answers_the_first_text_search_with_the_graph_until_the_graph_is_read` | PASA |
| `rg` y `Select-String` directos se guardan; los filtros de salida no | `detect/shell.rs` | `direct_searches_are_guarded_and_output_filters_are_not` | PASA |
| Búsquedas alimentadas por una lista de archivos | `detect/shell.rs` | `searches_fed_by_a_file_list_are_answered_with_the_graph_first` | PASA (fallaba: H1) |
| Las notificaciones del harness no reinician el turno | `UserPromptSubmit` + `assist::is_injected` | `a_harness_notification_keeps_the_lookup_turn` | PASA (nueva, H12) |
| Guards de CLAUDE.md (lockfile, `--no-verify`, `anvil run`) | PreToolUse | `the_guards_claude_md_names_answer_their_violations` | PASA |

Cobertura que ya existía y no se duplicó: las `instructions` de `initialize` del MCP (`crates/anvil-mcp/tests/search_tool.rs::initialize_states_the_lookup_order`), las pruebas unitarias del guard (`search_guard/tests.rs`), `search_cascade_e2e.rs`, el token guard (`daemon_token_guard_and_stats_e2e.rs`) y los escape hatches y la seguridad (`security_*_e2e.rs`).

## Hallazgos (de mayor a menor severidad)

### H1 · Alta — las búsquedas que reciben archivos por tubería, `xargs` o `-exec` se saltan el grafo
Pasan sin cascada las 5 variantes probadas: `find … | xargs grep`, `git ls-files | xargs rg`, `find … -exec grep … {} +`, `Get-ChildItem -Recurse | Select-String` y `gci -r | sls`. En Windows `gci -r | sls` es la forma idiomática de buscar en PowerShell.
- Causa: `crates/anvil-cli/src/commands/hook/search_guard/detect/shell.rs:91` devuelve `Call::Other` cuando `fed_by_pipe`, y `find -exec` no se expande como wrapper.
- Corrección: si quien produce la entrada es un listador de archivos (`find`, `fd`, `git ls-files`, `ls -R`, `Get-ChildItem`/`gci`/`dir`), el buscador que la recibe cuenta como búsqueda en el repo; además hay que expandir `find -exec/-execdir`. Los filtros de salida (`cargo test | grep`) se siguen permitiendo.

### H2 · Alta — la memoria relevante no llega por prompt con la configuración por defecto
SessionStart solo inyecta los títulos más recientes, con un tope de 450 tokens. Con 12 memorias más nuevas, una gotcha relevante ya queda fuera, y el hook del prompt no la trae porque prompt assist viene en `off` (`crates/anvil-core/src/config/prompt_assist.rs:18`). El mecanismo funciona: en modo `context` la recupera.
- Corrección (decisión de producto): activar por defecto la parte de memorias del prompt assist (sin código ni coaching), o cambiar el default a `context`.

### H3 · Media — abrir un archivo no muestra las memorias enlazadas a él
`PostToolUse` solo marca esas memorias como `needs_verification` (`crates/anvil-cli/src/commands/hook/tools.rs:84`). No le avisa al agente de que existe una gotcha sobre el archivo que está leyendo o editando.
- Corrección: en `PostToolUse` de Read/Edit, añadir una línea `[anvil-memory]` con las memorias cuyo `related_files` incluya el archivo, una vez por turno.

### H4 · Media — este repositorio no usa las pautas que publica
Están desactualizados `CLAUDE.md`, `AGENTS.md` y `.claude/skills/visual-qa`, y faltan `.claude/skills/living-docs` e `.claude/skills/improve-prompt`. El CLAUDE.md que leen los agentes aquí no tiene la línea "Lookup order: graph -> docs -> code … `grep` last". El último sync fue el 2026-11-24; esas plantillas cambiaron el 2026-11-27.
- Corrección: `anvil sync` con el binario actual (ver H6). La prueba `this_repository_runs_the_guidelines_it_ships` evita que vuelva a pasar.

### H5 · Media — `anvil doctor` da por buena la deriva
`check_adapters` (`crates/anvil-cli/src/commands/doctor.rs:80`) solo comprueba que los archivos existan: muestra `[OK] adapters` aunque CLAUDE.md esté viejo y falte una skill.
- Corrección: comparar el bloque gestionado y las skills embebidas con lo que escribiría `sync`, y avisar con `anvil sync`.

### H6 · Media (entorno) — el binario instalado es anterior a las correcciones
`~/.cargo/bin/anvil.exe` reporta 0.4.0 y se compiló el 2026-11-29 a las 00:08 (-04). HEAD es 0.5.0, y los fixes de las 11:18 (`511cdf6` fail-closed y cierre de bypasses del guard, `87f662f` redacción de secretos en memoria, `71cf389`, `6c4e36e`, `4791fe8`) no corren en los hooks ni en el MCP de las sesiones.
- Corrección: el procedimiento de la memoria `gotcha:install-anvil-binary` (build `--release`, reemplazar el exe, `anvil sync`).

### H7 · Baja — SessionStart lista títulos sin forma de abrirlos
`[gotcha] formatDate drops the timezone` no trae id, topic_key ni la indicación de usar `mem_get`. Para leer el cuerpo el agente tiene que hacer `mem_search` por el título.
- Corrección: añadir el `topic_key` (o el id) por entrada y la frase "open with `mem_get <key>`".

### H8 · Baja — el ciclo de tarea de CLAUDE.md no pide consultar memoria
El paso "**Analyze" (`templates/CLAUDE.md:30`) no menciona `mem_search`/`mem_context`. Solo se pide guardar memoria al final.
- Corrección: "Analyze (`mem_search` related decisions/gotchas, `search` the graph) -> `task_start` …".

### H9 · Baja — `code_exec` vuelve trivial saltarse la cascada
`code_exec` cuenta como consulta (`detect.rs:74`) y su script puede llamar a `grep` directamente (`crates/anvil-mcp/src/tools_codemode.rs:14`), así que un `code_exec` que solo hace grep desbloquea el turno sin pasar por el grafo.
- Corrección: marcar el turno como consultado solo si el script llamó a `search` o a `graph_*`.

### H10 · Baja — falso positivo con rutas en variables
`Select-String -Path $f`, con `$f` fuera del repo, se trata como búsqueda en el repo (`in_repo` resuelve `$f` como relativa; `detect.rs:173`). Pasó en esta misma revisión al filtrar el log de pruebas en `%TEMP%`. Repetir el comando lo deja pasar, así que solo cuesta un viaje extra.
- Corrección: las rutas con `$var`, `%VAR%` o `${…}` no deben contar como dentro del repo.

### H11 · Info — memoria de seguimiento desactualizada
`domain:open-followups` daba como pendientes "mem_search exige todas las palabras" y "SessionStart solo muestra decisiones", pero las dos pruebas correspondientes pasan. La memoria se actualizó en esta revisión con los hallazgos H1–H10.

### H12 · Baja — las notificaciones del harness reiniciaban el turno del guard (encontrado al corregir)
Las notificaciones de tareas en segundo plano llegan como `UserPromptSubmit`, y el hook borraba el estado del turno. Después de cada notificación, la siguiente búsqueda volvía a pasar por la cascada aunque el grafo ya se hubiera consultado. Pasó varias veces durante esta revisión.
- Corrección: `UserPromptSubmit` no reinicia el turno cuando el prompt es texto inyectado, que empieza con `<` (`assist::is_injected`).

### H13 · Media — copias viejas en `.harness/skills/` tapaban las skills publicadas (encontrado al corregir)
`anvil sync` trata cada `.harness/skills/<nombre>` como personalizada y la copia en `.claude/skills` y `.agents/skills` en lugar de la plantilla embebida. Este repo tenía 4 copias de su primer commit de auto-dogfooding (`2cce596`, 2026-11-21), ninguna con contenido propio:
- `ratchet-review` y `subagent-routing` eran idénticas a `templates/`.
- `memory-hygiene` y `visual-qa` eran versiones anteriores: les faltaban el protocolo de memoria y la verificación de cambios web.

`doctor` y el aviso de SessionStart omiten a propósito las skills personalizadas, así que daban OK. Solo `this_repository_runs_the_guidelines_it_ships` lo detectó, después del sync.
- Corrección: se borraron las 4 copias y se volvió a sincronizar. Si hiciera falta, se recuperan con `git checkout -- .harness/skills`.

## Correcciones aplicadas

| Hallazgo | Tarea | Corrección | Prueba |
| --- | --- | --- | --- |
| H1 | T-093 | Una búsqueda cuenta como búsqueda en el repo cuando recibe archivos de un listador (`find`, `fd`, `git ls-files`, `rg --files`, `Get-ChildItem`/`gci`/`dir`/`ls`) por cualquiera de estas vías: tubería, `xargs`/`parallel`, `find -exec` o `fd -x`. `shell/expand.rs` registra quién produce la entrada. Los filtros de salida (`cargo test \| grep`) siguen permitidos. | `searches_fed_by_a_file_list_are_answered_with_the_graph_first`; unitarias `searches_fed_by_a_file_list_are_guarded` y `name_filters_and_file_lists_outside_the_repo_are_not_searches` |
| H2 | T-094 | Nuevo modo `memory` de prompt assist, que ahora es el modo por defecto: trae solo memorias, sin código ni coaching (`[off\|memory\|context\|coach]`). | `a_prompt_recalls_a_matching_memory_older_than_the_session_window`; `prompt_assist_e2e.rs` |
| H3 | T-094 | `PostToolUse` de Read/Edit muestra hasta 3 memorias enlazadas al archivo, sin repetirlas en la sesión (`hook/memory_recall.rs`, `MemoryEngine::linked_to_file`). | `reading_a_file_brings_up_the_memories_linked_to_it`; `linked_to_file_lists_lessons_before_session_notes_newest_first` |
| H4 | T-096 | `anvil sync` con el binario 0.5.0, junto con la corrección de H13. | `this_repository_runs_the_guidelines_it_ships`, que ahora también compara `.agents/skills` |
| H5 | T-095 | `sync::outdated_files` compara los bloques gestionados y las skills embebidas con lo que escribiría `sync`. `doctor` falla mostrando la lista y SessionStart avisa de que hay que ejecutar `anvil sync`. | `doctor_reports_synced_files_that_drifted_from_the_templates`, `session_start_warns_when_the_instructions_are_out_of_date`; `anvil-adapters/tests/sync_drift.rs` |
| H6 | T-096 | `~/.cargo/bin/anvil.exe` se reemplazó por el build 0.5.0 y se reinició el daemon. | `anvil --version` → `anvil 0.5.0`; `anvil doctor` sin fallos |
| H7 | T-094 | Cada memoria de SessionStart lleva su `topic_key` (o id) y la indicación de abrirla con `mem_get <key>`. | `session_start_says_how_to_open_the_memories_it_lists` |
| H8 | T-094 | El paso Analyze de las plantillas (CLAUDE, AGENTS, CODEX, CURSOR, WINDSURF) empieza con `mem_search`. `memory-hygiene` incorpora la sección "0. The Protocol: Read Before You Work, Save After". | `claude_md_starts_every_task_with_a_memory_lookup` |
| H9 | T-093 | `code_exec` cuenta como consulta solo si el script llama a `search`, `context_pack` o `graph_*`. Un script que solo hace grep se trata como búsqueda. | `code_exec_consults_only_when_its_script_reads_the_graph` |
| H10 | T-093 | Las rutas con `$var`, `%VAR%` o `${…}` no cuentan como rutas del repo, salvo las que apuntan al directorio actual (`$pwd`, `$(pwd)`, `%cd%`). | `paths_held_in_variables_are_not_taken_for_the_repository` |
| H11 | T-092 | Se actualizó `domain:open-followups`. | — |
| H12 | T-093 | Ver H12. | `a_harness_notification_keeps_the_lookup_turn` |
| H13 | T-096 | Ver H13. | `this_repository_runs_the_guidelines_it_ships` |

### Registro del trabajo al cerrar cada tarea (al estilo de Engram)
Al cerrar una tarea, con `task_done` por MCP o con `anvil tasks done`, se guarda una memoria `session` con topic `session:task:<ID>`. Contiene qué se hizo, los archivos tocados, cómo se verificó y el historial de la tarea. Esa memoria dura 7 días, no se escribe en los chunks de git y aparece en sesiones posteriores. Las lecciones (decisiones, gotchas, causas no obvias) siguen guardándose a mano con `mem_save`, y el cierre lo recuerda.
- Cubierto por: `closing_a_task_records_the_work_and_brings_it_up_later` y `crates/anvil-mcp/tests/mcp_stdio.rs`.
- Funcionó en vivo al cerrar T-096: `memory: recorded session:task:T-096`.

### Verificación final
| Comprobación | Resultado |
| --- | --- |
| `cargo test --workspace` | PASA (todas las suites, exit 0) |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASA |
| `cargo fmt --all -- --check` | PASA |
| `anvil check --tier 0` | PASA (89 archivos cambiados) |
| `anvil doctor` | Todas las comprobaciones críticas pasan; `adapters: All files present and up to date` |

### Pendiente
- Nada está commiteado.
- Los servidores MCP de las sesiones abiertas siguen usando el binario 0.4.0 hasta que se reinicie la sesión o se reconecte el MCP. Después se pueden borrar las copias `~/.cargo/bin/anvil.exe.old-*`.
