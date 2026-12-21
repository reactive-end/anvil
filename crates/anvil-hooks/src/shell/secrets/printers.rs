//! Commands whose output is a credential.

/// Commands that print one, by the words they start with.
const PRINTERS: &[(&str, &[&str])] = &[
    ("gh", &["auth", "token"]),
    ("glab", &["auth", "token"]),
    ("gcloud", &["auth", "print-access-token"]),
    ("gcloud", &["auth", "print-identity-token"]),
    ("gcloud", &["auth", "application-default", "print-access-token"]),
    ("gcloud", &["secrets", "versions", "access"]),
    ("aws", &["configure", "export-credentials"]),
    ("aws", &["secretsmanager", "get-secret-value"]),
    ("aws", &["sts", "get-session-token"]),
    ("aws", &["sts", "assume-role"]),
    ("aws", &["ecr", "get-login-password"]),
    ("az", &["account", "get-access-token"]),
    ("az", &["keyvault", "secret", "show"]),
    ("heroku", &["auth:token"]),
    ("vault", &["kv", "get"]),
    ("vault", &["read"]),
    ("vault", &["print", "token"]),
    ("op", &["read"]),
    ("op", &["item", "get"]),
    ("pass", &["show"]),
    ("bw", &["get", "password"]),
    ("npm", &["token", "create"]),
];
/// Words of an AWS setting that names a credential (`aws_secret_access_key`, `aws_session_token`).
const SECRET_SETTINGS: &[&str] = &["secret", "session_token"];

/// Returns `true` when running `name args` prints a stored credential or a fresh token.
pub fn prints_credential(name: &str, args: &[String]) -> bool {
    let words: Vec<&str> =
        args.iter().map(String::as_str).filter(|arg| !arg.starts_with('-')).collect();
    let has = |flags: &[&str]| args.iter().any(|arg| flags.contains(&arg.as_str()));
    if PRINTERS.iter().any(|(tool, start)| *tool == name && words.starts_with(start)) {
        return true;
    }
    match (name, words.as_slice()) {
        ("gh", ["auth", "status", ..]) => has(&["--show-token", "-t"]),
        ("aws", ["configure", "get", setting, ..]) => {
            SECRET_SETTINGS.iter().any(|word| setting.contains(word))
        }
        ("aws", ["ssm", "get-parameter" | "get-parameters" | "get-parameters-by-path", ..]) => {
            has(&["--with-decryption"])
        }
        ("kubectl" | "oc", ["get", kind, ..]) => {
            let secrets = kind.split(['/', ',']).any(|k| matches!(k, "secret" | "secrets"));
            secrets && args.iter().any(|arg| prints_values(arg))
        }
        ("security", ["find-generic-password" | "find-internet-password", ..]) => {
            has(&["-w", "-g"])
        }
        _ => false,
    }
}

/// An output format of `kubectl get` that includes the values and not only the names.
fn prints_values(arg: &str) -> bool {
    let format = arg.trim_start_matches("--output=").trim_start_matches("-o").trim_matches('=');
    ["yaml", "json", "jsonpath", "go-template"].iter().any(|kind| format.starts_with(kind))
}
