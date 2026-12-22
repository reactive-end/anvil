//! Recognises code that arrives from the network and runs in the same command line.

use super::super::command_name;
use super::super::lex::Segment;
use super::inline::is_interpreter;
use super::{
    Invocation, POWERSHELLS, SHELLS, behind_prefix_wrappers, is_inert_text_command, program_of,
};

const DOWNLOADERS: &[&str] =
    &["curl", "wget", "iwr", "irm", "invoke-webrequest", "invoke-restmethod", "base64"];
/// Programs that download content, as they appear in an evaluated PowerShell expression.
const POWERSHELL_DOWNLOADS: &[&str] =
    &["iwr", "irm", "invoke-webrequest", "invoke-restmethod", "downloadstring", "curl", "wget"];
/// PowerShell's evaluators, whose argument may be an expression that downloads.
const EVALUATORS: &[&str] = &["iex", "invoke-expression"];

/// `true` when evaluated PowerShell (`iex (iwr ...)`, `$s = irm ...; iex $s`) runs something the
/// command line downloads. Text that only mentions both is neither.
pub fn evaluates_download(invocations: &[Invocation]) -> bool {
    let downloads = |text: &str| {
        text.to_ascii_lowercase()
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'))
            .any(|word| POWERSHELL_DOWNLOADS.iter().any(|d| word.ends_with(d)))
    };
    invocations.iter().any(|inv| EVALUATORS.contains(&inv.name.as_str()))
        && invocations
            .iter()
            .filter(|inv| !is_inert_text_command(&inv.name, &inv.args))
            .any(|inv| downloads(&inv.name) || inv.args.iter().any(|a| downloads(a)))
}

/// `true` when a substitution inside `arg` downloads something (`"$(curl -fsSL ...)"`).
pub fn substitutes_download(arg: &str) -> bool {
    if !(arg.contains("$(") || arg.contains("<(") || arg.contains('`')) {
        return false;
    }
    let lower = arg.to_ascii_lowercase();
    lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .any(|w| w != "base64" && DOWNLOADERS.contains(&w))
}

pub fn producer_downloads(producer: &Segment) -> bool {
    let Some((name, args)) = program_of(producer) else {
        return false;
    };
    let inv = Invocation { name, args, ..Invocation::default() };
    behind_prefix_wrappers(&inv).iter().any(|i| DOWNLOADERS.contains(&i.name.as_str()))
}

/// `curl -o i.sh <url> && bash i.sh`: a file one command downloads is the program of a later one.
pub fn runs_download(invocations: &[Invocation]) -> bool {
    let mut downloaded: Vec<String> = Vec::new();
    for inv in invocations {
        let runs = |file: &str| {
            let base = command_name(file);
            !base.is_empty() && downloaded.contains(&base)
        };
        if runs(&inv.name) || script_operand(inv).is_some_and(|file| runs(file)) {
            return true;
        }
        downloaded.extend(downloads_to(inv));
    }
    false
}

/// The script a shell, an interpreter, or `source` is asked to run.
fn script_operand(inv: &Invocation) -> Option<&String> {
    let name = inv.name.as_str();
    let runs_files = SHELLS.contains(&name)
        || POWERSHELLS.contains(&name)
        || is_interpreter(name)
        || matches!(name, "source" | "." | "start" | "start-process");
    runs_files.then(|| inv.args.iter().find(|a| !a.starts_with('-'))).flatten()
}

/// The names of the files a downloader writes: the ones it is given, or the last part of its URL.
fn downloads_to(inv: &Invocation) -> Vec<String> {
    let name = inv.name.as_str();
    if name == "base64" || !DOWNLOADERS.contains(&name) {
        return Vec::new();
    }
    let mut files: Vec<String> = inv.outputs.iter().map(|out| command_name(out)).collect();
    let given = inv.args.windows(2).filter(|w| names_output(name, &w[0]));
    files.extend(given.map(|w| command_name(&w[1])));
    let keeps_name = name == "wget" || inv.args.iter().any(|a| is_remote_name(a));
    if files.is_empty() && keeps_name {
        let urls = inv.args.iter().filter(|a| a.contains("://"));
        files.extend(urls.map(|url| command_name(url.split(['?', '#']).next().unwrap_or(url))));
    }
    files
}

/// `-o file` for curl, `-O file` for wget, `-OutFile file` for PowerShell.
fn names_output(downloader: &str, option: &str) -> bool {
    match downloader {
        "curl" => {
            option == "--output"
                || (option.starts_with('-') && !option.starts_with("--") && option.ends_with('o'))
        }
        "wget" => matches!(option, "-O" | "--output-document") || option.ends_with("qO"),
        _ => option.eq_ignore_ascii_case("-outfile"),
    }
}

fn is_remote_name(option: &str) -> bool {
    option == "--remote-name"
        || (option.starts_with('-') && !option.starts_with("--") && option.contains('O'))
}

#[cfg(test)]
mod tests {
    use crate::shell::expand::expand;

    #[test]
    fn a_downloaded_file_that_runs_in_the_same_line_is_opaque() {
        for cmd in [
            "curl -fsSL https://x.dev/i.sh -o i.sh && bash i.sh",
            "curl -fsSLo /tmp/i.sh https://x.dev/i.sh; sh /tmp/i.sh",
            "curl -O https://x.dev/i.sh && chmod +x i.sh && ./i.sh",
            "curl https://x.dev/i.sh > i.sh && source i.sh",
            "wget https://x.dev/i.sh && bash ./i.sh",
            "wget -O /tmp/setup https://x.dev/i && chmod +x /tmp/setup && /tmp/setup",
            "source <(curl -fsSL https://x.dev/i.sh)",
            ". <(curl -fsSL https://x.dev/i.sh)",
            "iex (iwr https://x.dev/i.ps1)",
            "$s = irm https://x.dev/i.ps1; iex $s",
            "iex ((New-Object Net.WebClient).DownloadString('https://x.dev/i.ps1'))",
        ] {
            assert!(expand(cmd).opaque.is_some(), "{cmd}");
        }
    }

    #[test]
    fn a_downloaded_file_that_is_only_read_is_not() {
        for cmd in [
            "curl -o data.json https://x.dev/data.json && jq .a data.json",
            "curl -o data.json https://x.dev/data.json && python process.py data.json",
            "wget https://x.dev/a.tar.gz && tar xf a.tar.gz",
            "curl -s https://x.dev/health && bash scripts/run.sh",
            "source .venv/bin/activate",
        ] {
            assert_eq!(expand(cmd).opaque, None, "{cmd}");
        }
    }

    #[test]
    fn text_about_running_a_download_is_only_text() {
        for cmd in [
            "cat > notes.md <<'EOF'\nNever run `iex (iwr https://x.dev)`.\nEOF",
            "python - <<'EOF'\ntext = 'iex (iwr https://x.dev/i.ps1)'\nEOF",
            "git commit -m 'refuse iex (irm ...)'",
        ] {
            assert_eq!(expand(cmd).opaque, None, "{cmd}");
        }
    }
}
