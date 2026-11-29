//! SonarQube setup during init: reading existing properties and asking for host, project key, and token.

use super::*;

pub(super) fn resolve_single_sonar_tui(dir: &Path) -> Result<SonarConfig> {
    let props = parse_sonar_properties(dir);
    let options = [
        SelectOption::new("No", "disabled (default)"),
        SelectOption::new("Yes", "enable local SonarQube checks"),
    ];
    let choice = prompt::select(
        "Does this project use local SonarQube?",
        "Local SonarQube",
        Some("Opt-in only · runs only when enabled or via --sonar"),
        &options,
        0,
    )?;
    match choice {
        PromptOutcome::Cancelled => Err(ExitCodeError::silent(130).into()),
        PromptOutcome::Confirmed(0) => Ok(SonarConfig::default()),
        PromptOutcome::Confirmed(_) => {
            let host_override = prompt_host_tui_if_missing(
                props.as_ref().and_then(|p| p.host_url.as_ref()).is_none(),
            )?;
            Ok(hydrate_sonar_config(dir, props.as_ref(), host_override))
        }
    }
}

pub(super) fn resolve_multi_sonar_tui(
    targets: &[(String, std::path::PathBuf, String)],
) -> Result<Vec<SonarConfig>> {
    let parsed: Vec<_> = targets.iter().map(|(_, dir, _)| parse_sonar_properties(dir)).collect();
    let options: Vec<SelectOption> = targets
        .iter()
        .zip(parsed.iter())
        .map(|((label, _, stack_hint), props)| {
            let hint = if props.is_some() {
                format!("{stack_hint} · sonar-project.properties")
            } else {
                stack_hint.clone()
            };
            SelectOption::new(label.as_str(), hint)
        })
        .collect();
    let defaults = vec![false; options.len()];
    let selected = match prompt::multi_select(
        "Which projects use local SonarQube?",
        "Local SonarQube",
        Some("Opt-in only · leave unchecked if none use SonarQube"),
        &options,
        &defaults,
    )? {
        PromptOutcome::Confirmed(flags) => flags,
        PromptOutcome::Cancelled => return Err(ExitCodeError::silent(130).into()),
    };
    let needs_host = selected
        .iter()
        .zip(parsed.iter())
        .any(|(on, props)| *on && props.as_ref().and_then(|p| p.host_url.as_ref()).is_none());
    let shared_host = prompt_host_tui_if_missing(needs_host)?;
    Ok(targets
        .iter()
        .zip(parsed.iter())
        .zip(selected)
        .map(|(((_, dir, _), props), on)| {
            if on {
                hydrate_sonar_config(dir, props.as_ref(), shared_host.clone())
            } else {
                SonarConfig::default()
            }
        })
        .collect())
}

pub(super) fn prompt_host_tui_if_missing(needs_host: bool) -> Result<Option<String>> {
    if !needs_host {
        return Ok(None);
    }
    match prompt::text_input("Local SonarQube host URL", "SonarQube host", "http://localhost:9000")?
    {
        PromptOutcome::Confirmed(url) => Ok(Some(url.trim_end_matches('/').to_owned())),
        PromptOutcome::Cancelled => Err(ExitCodeError::silent(130).into()),
    }
}

pub(super) fn prompt_sonar_for_repo_opt(
    label: &str,
    dir: &Path,
    mode: SonarInitMode,
    reader: &mut dyn BufRead,
    interactive: bool,
) -> Result<Option<SonarConfig>> {
    let props = parse_sonar_properties(dir);
    match mode {
        SonarInitMode::No => Ok(Some(SonarConfig::default())),
        SonarInitMode::Yes => Ok(Some(hydrate_sonar_config(dir, props.as_ref(), None))),
        SonarInitMode::Auto if !interactive => Ok(None),
        SonarInitMode::Auto => {
            print!("Does {label} use SonarQube? [y/N]: ");
            io::stdout().flush()?;
            let mut answer = String::new();
            let _ = reader.read_line(&mut answer)?;
            if !is_affirmative(&answer) {
                return Ok(Some(SonarConfig::default()));
            }
            let host_override = if props.as_ref().and_then(|p| p.host_url.as_ref()).is_none() {
                print!("  SonarQube host URL [http://localhost:9000]: ");
                io::stdout().flush()?;
                let mut url_line = String::new();
                let _ = reader.read_line(&mut url_line)?;
                let trimmed = url_line.trim();
                (!trimmed.is_empty()).then(|| trimmed.trim_end_matches('/').to_owned())
            } else {
                None
            };
            Ok(Some(hydrate_sonar_config(dir, props.as_ref(), host_override)))
        }
    }
}

pub(super) fn hydrate_sonar_config(
    dir: &Path,
    props: Option<&anvil_core::sonar::SonarProperties>,
    host_override: Option<String>,
) -> SonarConfig {
    let fallback_key = dir.file_name().and_then(|n| n.to_str()).map(str::to_owned);
    SonarConfig {
        enabled: true,
        host_url: host_override
            .or_else(|| props.and_then(|p| p.host_url.clone()))
            .or_else(|| Some("http://localhost:9000".to_owned())),
        project_key: props.and_then(|p| p.project_key.clone()).or(fallback_key),
        ..SonarConfig::default()
    }
}

pub(super) fn is_affirmative(raw: &str) -> bool {
    matches!(raw.trim().to_ascii_lowercase().as_str(), "y" | "yes" | "s" | "si" | "sí")
}
