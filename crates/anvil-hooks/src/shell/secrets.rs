//! Secret and credential exposure: files that hold credentials, and commands that print them.

mod files;
mod printers;

use super::expand::{Invocation, is_search_command, string_literals};
use super::git::split_git_subcommand;

pub use files::is_secret_file;
use files::{matches_secret_name, names_secret};

const READ_DESCRIPTION: &str = "reading or copying a secret/credential file from shell";
const PRINT_DESCRIPTION: &str = "printing a stored credential or access token";

const READERS: &[&str] = &[
    "cat",
    "tac",
    "nl",
    "bat",
    "type",
    "get-content",
    "gc",
    "head",
    "tail",
    "less",
    "more",
    "sed",
    "awk",
    "gawk",
    "perl",
    "base64",
    "xxd",
    "od",
    "hexdump",
    "strings",
    "cut",
    "sort",
    "uniq",
    "jq",
    "yq",
    "paste",
    "diff",
    "cmp",
    "curl",
    "wget",
    "scp",
    "rsync",
    "zip",
    "tar",
    "gzip",
    "openssl",
    "dd",
    "import-csv",
    "source",
    ".",
    "vi",
    "vim",
    "nvim",
    "view",
    "ex",
    "ed",
    "nano",
    "emacs",
    "rev",
    "fold",
    "column",
];
/// Readers that send what they read somewhere else instead of showing it.
const SENDERS: &[&str] = &["curl", "wget", "openssl", "scp", "rsync", "zip", "tar", "gzip", "dd"];
const COPIERS: &[&str] = &["cp", "copy", "mv", "move", "copy-item", "cpi", "move-item", "mi", "ln"];
const EXPRESSION_FIRST: &[&str] = &["sed", "awk", "gawk", "jq", "yq", "perl"];
const CODE_READ_MARKERS: &[&str] = &[
    "open(",
    "read_text",
    "read_bytes",
    "readFile",
    "File.read",
    "IO.read",
    "file_get_contents",
    "readlines",
    "createReadStream",
    "ReadAllText",
    "Bun.file",
    "readTextFile",
];
/// Libraries that load `.env` without naming it.
const DOTENV_LOADERS: &[&str] = &["dotenv", "loadEnvFile"];
/// The whole environment, or everything a loader returns, as inline source prints it.
const ENVIRONMENT_DUMPS: &[&str] = &[
    "process.env)",
    "process.env,",
    "os.environ)",
    "ENV.to_h",
    "dotenv_values(",
    ".parsed",
    "config())",
];
const CODE_PRINTERS: &[&str] = &["print", "console.log", "puts ", "echo "];

/// Describes why `inv` exposes a secret, or `None` when it does not.
pub fn describe(inv: &Invocation) -> Option<&'static str> {
    let exposes = inv.inputs.iter().any(|path| is_secret_file(path))
        || secret_operands(inv).iter().any(|op| names_secret(op) || matches_secret_name(op));
    if exposes {
        return Some(READ_DESCRIPTION);
    }
    prints_credential(inv).then_some(PRINT_DESCRIPTION)
}

/// Describes secret reads inside inline interpreter source.
pub fn describe_code(code: &str) -> Option<&'static str> {
    let has = |markers: &[&str]| markers.iter().any(|marker| code.contains(marker));
    let reads = has(CODE_READ_MARKERS) && string_literals(code).iter().any(|lit| names_secret(lit));
    let dumps = has(DOTENV_LOADERS) && has(ENVIRONMENT_DUMPS) && has(CODE_PRINTERS);
    (reads || dumps).then_some(READ_DESCRIPTION)
}

/// The command prints a credential where the agent sees it: straight to the terminal, or through a
/// program that shows what it reads. A token captured in a variable or piped into the program that
/// needs it stays out of sight.
fn prints_credential(inv: &Invocation) -> bool {
    if inv.captured_out {
        return false;
    }
    let name = inv.name.as_str();
    let shows_input = name == "tee"
        || is_search_command(name)
        || (READERS.contains(&name) && !SENDERS.contains(&name));
    let source = inv.piped_from.as_ref().filter(|_| shows_input);
    printers::prints_credential(name, &inv.args)
        || source.is_some_and(|(name, args)| printers::prints_credential(name, args))
}

fn secret_operands(inv: &Invocation) -> Vec<&str> {
    let name = inv.name.as_str();
    if name == "git" {
        return match split_git_subcommand(&inv.args) {
            Some(("show" | "diff" | "cat-file" | "blame" | "grep" | "log", rest)) => {
                rest.iter().map(String::as_str).collect()
            }
            _ => Vec::new(),
        };
    }
    let operands = inv.args.iter().map(String::as_str).filter(|a| !a.starts_with('-'));
    if COPIERS.contains(&name) {
        let mut sources: Vec<&str> = operands.collect();
        if sources.len() > 1 {
            sources.pop();
        }
        return sources;
    }
    if is_search_command(name) || EXPRESSION_FIRST.contains(&name) {
        return operands.skip(1).collect();
    }
    if READERS.contains(&name) {
        return operands.collect();
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use crate::shell::expand::expand;

    fn exposes(cmd: &str) -> bool {
        let expansion = expand(cmd);
        expansion.invocations.iter().any(|inv| super::describe(inv).is_some())
            || expansion.inline_code.iter().any(|code| super::describe_code(code).is_some())
    }

    #[test]
    fn reading_credentials_is_described_however_it_is_done() {
        for cmd in [
            "cat .e*",
            "vim .env",
            "nano ~/.aws/credentials",
            "cat ~/.config/gh/hosts.yml",
            "cat terraform.tfstate",
            "head ~/.pgpass",
            "cat ~/.claude/.credentials.json",
            "sort < ~/.vault-token",
            "gh auth token",
            "gcloud auth print-access-token",
            "aws configure get aws_secret_access_key",
            "aws secretsmanager get-secret-value --secret-id db",
            "az account get-access-token",
            "gh auth token | cat",
            "kubectl get secret db -o yaml",
            "node -e \"require('dotenv').config(); console.log(process.env)\"",
        ] {
            assert!(exposes(cmd), "{cmd}");
        }
    }

    #[test]
    fn using_a_credential_without_showing_it_is_routine() {
        for cmd in [
            "TOKEN=$(gh auth token) npm publish",
            "aws ecr get-login-password | docker login --username AWS --password-stdin x",
            "gh auth token | docker login ghcr.io -u me --password-stdin",
            "gh auth status",
            "aws configure get region",
            "kubectl get secret",
            "kubectl get pods -o yaml",
            "node -e \"require('dotenv').config(); require('./seed')\"",
            "cat .env.example",
            "cat .eslintrc.json",
            "ls .e*",
        ] {
            assert!(!exposes(cmd), "{cmd}");
        }
    }
}
