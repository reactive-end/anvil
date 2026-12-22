//! Credentials recognised by what names them: `DB_PASS=...`, `"token": "..."`, "the password is ...",
//! `curl -u user:...`. The name alone proves little (`token: string`, `max_tokens: 4096`), so the
//! value has to look like one too.

use std::sync::OnceLock;

use regex::{Captures, Regex};

const REDACTED: &str = "[REDACTED]";

/// Names whose value is a credential whatever it looks like.
const STRONG_PAIR: &str = concat!(
    r#"(?i)((?:^|[^A-Za-z0-9])["']?[A-Za-z0-9_.-]*?"#,
    r"(?:aws_secret_access_key|app[_-]?key|api[_-]?key|secret[_-]?key|access[_-]?token",
    r"|auth[_-]?token|refresh[_-]?token|client[_-]?secret|private[_-]?key|encryption[_-]?key",
    r"|password|passwd|passphrase|pwd|contraseña|contrasena|[_-]pass)",
    r#"["']?)(\s*[:=]\s*["']?)([^\s"'`,;]{4,})"#,
);
/// Names that often hold a credential, and as often a type, a count, or an identifier.
const WEAK_PAIR: &str = concat!(
    r#"(?i)((?:^|[^A-Za-z0-9])["']?[A-Za-z0-9_.-]*?"#,
    r"(?:token|secret|credentials?|clave|signature|session[_-]?id|cookie|pass|pat)",
    r#"["']?)(\s*[:=]\s*["']?)([^\s"'`,;]{8,})"#,
);
/// "the password for admin is hunter2", "la clave es Secreta123".
const PROSE: &str = concat!(
    r"(?i)(\b(?:password|passwd|passphrase|contraseña|contrasena|clave|token|secret)\b",
    r"(?:\s+(?:for|de|del|para|of)\s+\S+(?:\s+\S+)?)?\s+(?:is|es|was|era)\s*:?\s+)",
    r#"(["'`]?)([^\s"'`,;]{4,})"#,
);
const CURL_LOGIN: &str = r"(?i)(\s(?:-u|--user)[ =]?\s*[^:\s]+:)(\S+)";

/// Words that stand where a value would go: types, placeholders, and expressions that read it.
const PLACEHOLDERS: &[&str] = &[
    "string",
    "str",
    "&str",
    "text",
    "number",
    "int",
    "bool",
    "boolean",
    "null",
    "none",
    "nil",
    "undefined",
    "true",
    "false",
    "optional",
    "required",
    "redacted",
    "changeme",
    "example",
    "option<string>",
    "any",
    "unknown",
    "bytes",
    "secretstr",
    "varchar",
];

struct Patterns {
    strong: Regex,
    weak: Regex,
    prose: Regex,
    login: Regex,
}

fn patterns() -> Option<&'static Patterns> {
    static COMPILED: OnceLock<Option<Patterns>> = OnceLock::new();
    COMPILED
        .get_or_init(|| {
            Some(Patterns {
                strong: Regex::new(STRONG_PAIR).ok()?,
                weak: Regex::new(WEAK_PAIR).ok()?,
                prose: Regex::new(PROSE).ok()?,
                login: Regex::new(CURL_LOGIN).ok()?,
            })
        })
        .as_ref()
}

pub fn redact(text: &str) -> String {
    let Some(patterns) = patterns() else {
        return text.to_owned();
    };
    let keep_unless = |looks: fn(&str) -> bool| {
        move |found: &Captures<'_>| {
            let (value, tail) = split_punctuation(&found[3]);
            if looks(value) {
                format!("{}{}{REDACTED}{tail}", &found[1], &found[2])
            } else {
                found[0].to_owned()
            }
        }
    };
    let text = patterns.strong.replace_all(text, keep_unless(is_value));
    let text = patterns.weak.replace_all(&text, keep_unless(is_random));
    let text = patterns.prose.replace_all(&text, |found: &Captures<'_>| {
        let (value, tail) = split_punctuation(&found[3]);
        // In Spanish `clave` is any key, so only a value nobody would name a column with counts.
        let ambiguous = found[1].to_lowercase().contains("clave");
        let secret = if ambiguous { classes(value) >= 3 } else { is_unlike_a_word(value) };
        if secret {
            format!("{}{}{REDACTED}{tail}", &found[1], &found[2])
        } else {
            found[0].to_owned()
        }
    });
    let login = |found: &Captures<'_>| {
        let ids = found[2].chars().all(|c| c.is_ascii_digit());
        if ids || !is_value(&found[2]) {
            found[0].to_owned()
        } else {
            format!("{}{REDACTED}", &found[1])
        }
    };
    patterns.login.replace_all(&text, login).into_owned()
}

/// A sentence's closing punctuation is not part of the value.
fn split_punctuation(value: &str) -> (&str, &str) {
    let end = value.trim_end_matches(['.', ')', ']', '}', '?', ':']).len();
    if end == 0 { (value, "") } else { value.split_at(end) }
}

/// A literal, and not a type, a placeholder, or an expression that reads the value from elsewhere.
fn is_value(value: &str) -> bool {
    let lower = value.to_lowercase();
    let reads_elsewhere = value.starts_with(['$', '<', '%', '{', '['])
        || value.contains(['(', '|'])
        || ["process.env", "os.environ", "env.", "self.", "this.", "config.", "secrets."]
            .iter()
            .any(|source| lower.starts_with(source));
    !reads_elsewhere
        && !PLACEHOLDERS.contains(&lower.as_str())
        && !lower.chars().all(|c| matches!(c, '*' | 'x' | '.' | '-' | '_'))
}

/// A literal that reads like generated text: long, with letters and digits mixed.
fn is_random(value: &str) -> bool {
    let long_enough = value.chars().count() >= 12 || (value.len() >= 8 && classes(value) >= 3);
    is_value(value) && long_enough && !is_path_or_number(value) && {
        value.contains(|c: char| c.is_ascii_digit())
            && value.contains(|c: char| c.is_ascii_alphabetic())
    }
}

fn is_path_or_number(value: &str) -> bool {
    value.contains("::")
        || value.starts_with(['/', '.', '~'])
        || value.contains("://")
        || value.rsplit_once('.').is_some_and(|(_, ext)| {
            (1..=4).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_lowercase())
        })
}

fn is_unlike_a_word(value: &str) -> bool {
    // A short number is a mode, a port, or a count.
    let number = value.len() < 6 && value.chars().all(|c| c.is_ascii_digit());
    is_value(value)
        && !number
        && value.contains(|c: char| c.is_ascii_digit() || "!@#$%^&*+=".contains(c))
        && !is_path_or_number(value)
}

/// How many kinds of character `value` mixes: lowercase, uppercase, digits, symbols.
fn classes(value: &str) -> usize {
    let has = |test: fn(char) -> bool| usize::from(value.contains(test));
    has(|c| c.is_lowercase())
        + has(|c| c.is_uppercase())
        + has(|c| c.is_ascii_digit())
        + has(|c| "!@#$%^&*+=/".contains(c))
}

#[cfg(test)]
mod tests {
    use super::super::redact_text;

    /// A value shaped like a credential, assembled here so no scanner takes this file for a leak.
    fn sample(prefix: &str, unit: &str, times: usize) -> String {
        format!("{prefix}{}", unit.repeat(times))
    }

    #[test]
    fn named_credentials_are_redacted_in_every_spelling() {
        for (text, secret) in [
            ("TOKEN=ab12cd34ef56gh78", "ab12cd34ef56gh78"),
            ("SLACK_TOKEN: ab12cd34ef56gh78", "ab12cd34ef56gh78"),
            ("SECRET: 9f8e7d6c5b4a3210", "9f8e7d6c5b4a3210"),
            ("DB_PASS=hunter2", "hunter2"),
            ("db_password = \"correcthorse\"", "correcthorse"),
            ("contraseña: MiClave2026", "MiClave2026"),
            ("clave = Secreta123!", "Secreta123!"),
            ("{\"session_id\": \"a1b2c3d4e5f6a7b8\"}", "a1b2c3d4e5f6a7b8"),
            ("the password is hunter2.", "hunter2"),
            ("The password for the admin is s3cret!", "s3cret!"),
            ("la clave es Secreta123", "Secreta123"),
            ("la contraseña de root es toor99", "toor99"),
            ("curl -u admin:hunter2 https://x.dev", "hunter2"),
        ] {
            let redacted = redact_text(text);
            assert!(!redacted.contains(secret), "{text} -> {redacted}");
            assert!(redacted.contains("[REDACTED"), "{text} -> {redacted}");
        }
    }

    #[test]
    fn vendor_tokens_are_redacted_without_a_name() {
        for token in [
            sample("hf_", "aB3", 12),
            sample("ya29.", "a0Bc", 8),
            sample("ATATT3", "xFf0", 8),
            sample("squ_", "0a1b", 10),
            sample("sqa_", "0a1b", 10),
            sample("dckr_pat_", "aB3", 9),
            sample("hvs.", "CAES", 8),
        ] {
            let redacted = redact_text(&format!("found {token} in the log"));
            assert!(!redacted.contains(&token), "{redacted}");
        }
        let aws = sample("", "wJalrXUtn/", 3) + "K7MDENG0bP";
        assert!(!redact_text(&format!("the AWS secret {aws} leaked")).contains(&aws));
    }

    #[test]
    fn code_and_prose_about_credentials_stay_readable() {
        for text in [
            "token: string",
            "max_tokens: 4096",
            "password: String",
            "secret: Secret::new()",
            "token = parse_token(input)",
            "TOKEN=$GITHUB_TOKEN",
            "password: process.env.DB_PASSWORD",
            "token_guard: max_text_lines",
            "the password is required.",
            "The state file holding the token is 0600 on Unix",
            "the token is stored in the keychain",
            "la clave es topic_key",
            "la clave es sha256",
            "clave: decision:route-global-prefix",
            "secret: crates/anvil-hooks/src/shell/secrets.rs",
            "docker run -u 1000:1000 image",
            "commit 2374acae0854e1f0a9b8c7d6e5f40312aabbccdd fixes the aws rule",
        ] {
            assert_eq!(redact_text(text), text);
        }
    }
}
