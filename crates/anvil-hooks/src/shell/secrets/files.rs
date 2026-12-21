//! Which file names usually hold credentials.

/// Endings of the templates that document an environment file without its values.
const TEMPLATE_ENDINGS: &[&str] = &[".example", ".sample", ".template", ".dist", ".schema"];
const SECRET_NAMES: &[&str] = &[
    ".env",
    ".envrc",
    ".npmrc",
    ".pypirc",
    ".netrc",
    "_netrc",
    ".git-credentials",
    ".pgpass",
    ".my.cnf",
    ".mylogin.cnf",
    ".htpasswd",
    ".vault-token",
    ".dockercfg",
    ".credentials.json",
    "credentials.json",
    "credentials.tfrc.json",
    "application_default_credentials.json",
    "access_tokens.db",
    "credentials.db",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
];
const SECRET_EXTENSIONS: &[&str] = &[
    ".pem",
    ".key",
    ".p12",
    ".pfx",
    ".jks",
    ".keystore",
    ".kdbx",
    ".ppk",
    ".tfstate",
    ".tfstate.backup",
    ".tfvars",
    ".tfvars.json",
];
const SECRET_SUFFIX_PATHS: &[&str] = &[
    ".aws/credentials",
    ".kube/config",
    ".docker/config.json",
    ".cargo/credentials",
    ".cargo/credentials.toml",
    ".config/gh/hosts.yml",
    "github cli/hosts.yml",
    ".codex/auth.json",
    ".gem/credentials",
    ".m2/settings-security.xml",
];
/// Files of `~/.ssh` that hold no private key.
const SSH_PUBLIC: &[&str] = &["config", "known_hosts", "known_hosts.old", "authorized_keys"];
/// Words that mark a `.pem` as a certificate or public key, which is meant to be shared.
const PUBLIC_PEM: &[&str] = &["cert", "crt", "chain", "bundle", "public", "pub", "ca"];

/// Returns `true` when `path` names a file that usually holds credentials.
pub fn is_secret_file(path: &str) -> bool {
    let norm = path.trim().replace('\\', "/").to_ascii_lowercase();
    let name = norm.rsplit('/').next().unwrap_or(&norm);
    if TEMPLATE_ENDINGS.iter().any(|ending| name.ends_with(ending)) || is_public_pem(name) {
        return false;
    }
    SECRET_NAMES.contains(&name)
        || name.starts_with(".env.")
        || name == ".env*"
        || (name.contains("firebase-adminsdk") && name.ends_with(".json"))
        || SECRET_EXTENSIONS
            .iter()
            .any(|ext| name.strip_suffix(ext).is_some_and(|stem| !stem.is_empty()))
        || SECRET_SUFFIX_PATHS.iter().any(|suffix| norm.ends_with(suffix))
        || is_ssh_private(&norm, name)
}

/// `ca.pem`, `fullchain.pem`, `server-cert.pem`: certificates, unless the name also says `key`.
fn is_public_pem(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".pem") else {
        return false;
    };
    let private = stem.contains("key") || stem.contains("priv");
    let words = || stem.split(|c: char| !c.is_ascii_alphanumeric());
    !private
        && (words().any(|word| PUBLIC_PEM.contains(&word.trim_end_matches(char::is_numeric)))
            || stem.ends_with("chain")
            || stem.ends_with("cert"))
}

fn is_ssh_private(norm: &str, name: &str) -> bool {
    let folder = norm.strip_suffix(name).unwrap_or_default();
    folder.ends_with(".ssh/")
        && !name.is_empty()
        && !name.contains('*')
        && !name.ends_with(".pub")
        && !SSH_PUBLIC.contains(&name)
}

/// Accepts plain paths plus `@file`, `key=@file`, `if=file`, and `rev:path` operand forms.
pub fn names_secret(operand: &str) -> bool {
    if operand.contains(char::is_whitespace) || operand.contains("://") {
        return false;
    }
    let tail = operand.rsplit(['@', '=']).next().unwrap_or(operand);
    let rev_path = tail.rsplit(':').next().unwrap_or(tail);
    is_secret_file(tail) || is_secret_file(rev_path)
}

/// A dotfile or `id_` pattern the shell would expand to a secret (`.e*`, `~/.ssh/id_*`). Broader
/// patterns (`*.json`) match far more than credentials and say nothing.
pub fn matches_secret_name(operand: &str) -> bool {
    let norm = operand.trim().replace('\\', "/").to_ascii_lowercase();
    let pattern = norm.rsplit('/').next().unwrap_or(&norm);
    let aimed = pattern.starts_with('.') || pattern.starts_with("id_");
    aimed
        && pattern.contains(['*', '?'])
        && SECRET_NAMES.iter().any(|name| matches_glob(pattern.as_bytes(), name.as_bytes()))
}

fn matches_glob(pattern: &[u8], name: &[u8]) -> bool {
    match (pattern.split_first(), name.split_first()) {
        (None, None) => true,
        (Some((b'*', rest)), _) => (0..=name.len()).any(|skip| matches_glob(rest, &name[skip..])),
        (Some((b'?', rest)), Some((_, tail))) => matches_glob(rest, tail),
        (Some((want, rest)), Some((got, tail))) if want == got => matches_glob(rest, tail),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_files_are_recognised() {
        for path in [
            ".env",
            "apps/api/.env.local",
            ".env.*",
            "**/.env*",
            "~/.claude/.credentials.json",
            "~/.cargo/credentials.toml",
            "~/.config/gh/hosts.yml",
            "infra/terraform.tfstate",
            "infra/terraform.tfstate.backup",
            "infra/prod.tfvars",
            "~/.pgpass",
            "~/.my.cnf",
            "conf/.htpasswd",
            "~/.vault-token",
            "~/.codex/auth.json",
            "~/.config/gcloud/application_default_credentials.json",
            "~/.terraform.d/credentials.tfrc.json",
            "shop-firebase-adminsdk-x1.json",
            "C:\\Users\\ada\\.ssh\\deploy_key",
            "certs/server-key.pem",
            "certs/privkey.pem",
            "certs/server.pem",
            "certs/server.key",
        ] {
            assert!(is_secret_file(path), "{path}");
        }
    }

    #[test]
    fn templates_and_public_material_are_not_secret() {
        for path in [
            ".env.example",
            ".env.local.example",
            "prod.tfvars.example",
            "certs/ca.pem",
            "certs/fullchain.pem",
            "certs/server-cert.pem",
            "certs/rds-ca-bundle.pem",
            "keys/public.pem",
            "~/.ssh/config",
            "~/.ssh/known_hosts",
            "~/.ssh/id_ed25519.pub",
            "src/environment.ts",
            "src/credentials.ts",
            "locales/keys.json",
        ] {
            assert!(!is_secret_file(path), "{path}");
        }
    }

    #[test]
    fn patterns_that_expand_to_a_secret_name_it() {
        for operand in [".e*", ".en?", ".*", "~/.ssh/id_*", ".n*rc"] {
            assert!(matches_secret_name(operand), "{operand}");
        }
        for operand in ["*.json", "*", ".eslint*", "src/*.rs", ".gitignore"] {
            assert!(!matches_secret_name(operand), "{operand}");
        }
    }
}
