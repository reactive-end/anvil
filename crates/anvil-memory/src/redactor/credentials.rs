//! Credentials recognised by their own shape: a vendor's prefix, a key block, a login in a URL.

use std::borrow::Cow;
use std::sync::OnceLock;

use regex::Regex;

/// Each pattern with what replaces it, in the order they apply.
const RULES: &[(&str, &str)] = &[
    // An unclosed `<private>` hides everything after it rather than leaking it.
    (r"(?is)<private>.*?(?:</private>|\z)", ""),
    (
        r"(?is)-----BEGIN [A-Z0-9 _-]*PRIVATE KEY-----.*?(?:-----END [A-Z0-9 _-]*PRIVATE KEY-----|\z)",
        "[REDACTED_PRIVATE_KEY]",
    ),
    (r"(?i)([a-z][a-z0-9+.-]*://[^:/\s@]*:)([^@\s]+)(@)", "${1}[REDACTED]${3}"),
    (r"(?i)\bBearer\s+[A-Za-z0-9\-._~+/]+=*", "Bearer [REDACTED_TOKEN]"),
    (r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\b", "[REDACTED_JWT]"),
    (r"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b", "[REDACTED_GITHUB_TOKEN]"),
    (r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b", "[REDACTED_AWS_KEY]"),
    (r"\bAIza[0-9A-Za-z\-_]{35}\b", "[REDACTED_GCP_KEY]"),
    (r"\bya29\.[A-Za-z0-9_-]{20,}", "[REDACTED_GCP_TOKEN]"),
    (r"\b(?:sk|rk)_(?:live|test)_[A-Za-z0-9]{16,}\b", "[REDACTED_STRIPE_KEY]"),
    (r"\b(?:xox[baprse]|xapp)-[A-Za-z0-9-]{10,}\b", "[REDACTED_SLACK_TOKEN]"),
    (r"\bsk-[A-Za-z0-9_\-]{20,}\b", "[REDACTED_API_KEY]"),
    (
        concat!(
            r"\b(?:glpat-[A-Za-z0-9_-]{20,}",
            r"|SG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}",
            r"|npm_[A-Za-z0-9]{36}",
            r"|pypi-[A-Za-z0-9_-]{50,}",
            r"|hf_[A-Za-z0-9]{30,}",
            r"|AT[AC]TT3[A-Za-z0-9_=-]{20,}",
            r"|sq[uap]_[a-f0-9]{40}",
            r"|dop_v1_[a-f0-9]{64}",
            r"|dckr_pat_[A-Za-z0-9_-]{20,}",
            r"|shp(?:at|ss|ca|pa)_[a-fA-F0-9]{32}",
            r"|hv[sb]\.[A-Za-z0-9_-]{20,}",
            r"|whsec_[A-Za-z0-9]{24,}",
            r"|lin_api_[A-Za-z0-9]{30,}",
            r"|figd_[A-Za-z0-9_-]{30,}",
            r"|AGE-SECRET-KEY-1[A-Z0-9]{50,})",
        ),
        "[REDACTED_TOKEN]",
    ),
    (r"(?i)\bBasic\s+[A-Za-z0-9+/]{12,}=*", "Basic [REDACTED_TOKEN]"),
    (r"(?i)\b(AccountKey|SharedAccessKey)=([A-Za-z0-9+/=]{16,})", "${1}=[REDACTED]"),
];
/// A bare AWS secret access key: 40 characters with no prefix of their own.
const AWS_SECRET: &str = r"(^|[^A-Za-z0-9/+=])([A-Za-z0-9/+]{40})($|[^A-Za-z0-9/+=])";

fn rules() -> &'static [(Regex, &'static str)] {
    static COMPILED: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    COMPILED.get_or_init(|| {
        RULES.iter().filter_map(|(re, rep)| Some((Regex::new(re).ok()?, *rep))).collect()
    })
}

fn aws_secret_re() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| Regex::new(AWS_SECRET).ok()).as_ref()
}

pub fn redact(input: &str) -> String {
    let mut current = Cow::Borrowed(input);
    for (regex, replacement) in rules() {
        if let Cow::Owned(updated) = regex.replace_all(&current, *replacement) {
            current = Cow::Owned(updated);
        }
    }
    redact_aws_secret(&current)
}

/// Text that talks about AWS and holds a 40-character mixed value names a secret access key; a
/// commit hash is as long, but only hexadecimal.
fn redact_aws_secret(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let Some(regex) = aws_secret_re().filter(|_| lower.contains("aws")) else {
        return text.to_owned();
    };
    let replace = |found: &regex::Captures<'_>| {
        let value = &found[2];
        let mixed = value.contains(|c: char| c.is_ascii_uppercase())
            && value.contains(|c: char| c.is_ascii_lowercase())
            && value.contains(|c: char| c.is_ascii_digit());
        if mixed {
            format!("{}[REDACTED_AWS_SECRET]{}", &found[1], &found[3])
        } else {
            found[0].to_owned()
        }
    };
    regex.replace_all(text, replace).into_owned()
}

#[cfg(test)]
mod tests {
    use super::RULES;

    #[test]
    fn every_rule_compiles() {
        assert_eq!(super::rules().len(), RULES.len());
        assert!(super::aws_secret_re().is_some());
    }
}
