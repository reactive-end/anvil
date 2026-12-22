//! Properties of the redactor over generated text: a secret never survives next to anything, and
//! redacting twice changes nothing.

use anvil_memory::redactor::redact_text;
use proptest::prelude::*;
use proptest::sample::select;

/// Tokens recognised by their own shape.
fn token() -> impl Strategy<Value = String> {
    prop_oneof![
        "ghp_[A-Za-z0-9]{36}",
        "github_pat_[A-Za-z0-9]{22}_[A-Za-z0-9]{59}",
        "AKIA[0-9A-Z]{16}",
        "AIza[0-9A-Za-z]{35}",
        "sk_live_[A-Za-z0-9]{24}",
        "sk-ant-api03-[A-Za-z0-9]{40}",
        "xoxb-[0-9]{12}-[A-Za-z0-9]{24}",
        "glpat-[A-Za-z0-9]{20}",
        "npm_[A-Za-z0-9]{36}",
        "hf_[A-Za-z0-9]{34}",
        "eyJ[A-Za-z0-9]{20}\\.eyJ[A-Za-z0-9]{30}\\.[A-Za-z0-9]{43}",
    ]
}

/// A value only its name gives away.
fn named_secret() -> impl Strategy<Value = (String, String)> {
    let shapes = select(vec![
        "password=@",
        "DB_PASSWORD='@'",
        "api_key: @",
        "API_KEY = \"@\"",
        "{\"client_secret\":\"@\"}",
        "{ \"apiKey\" : \"@\", \"id\": 1 }",
        "export AWS_SECRET_ACCESS_KEY=@",
        "let access_token = \"@\";",
        "Authorization: Bearer @",
        "postgres://app:@@db.internal:5432/shop",
        "curl -u admin:@ https://example.com",
        "the password is @",
        "refreshToken=@&next=1",
        "encryption-key: '@'",
    ]);
    (shapes, "[A-Z][a-z]{3}[0-9]{4}[A-Za-z0-9]{12}")
        .prop_map(|(shape, value)| (shape.replacen('@', &value, 1), value))
}

/// Text around the secret that cannot be read as part of it.
fn beside() -> impl Strategy<Value = String> {
    prop_oneof![
        select(vec![
            "", " ", "\n", "\t", "\"", "'", "`", "(", ")", ",", ";", "|", "\r\n", "¿", "é "
        ])
        .prop_map(str::to_owned),
        "[a-z ]{0,12} ",
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 1500, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_token_never_survives_whatever_stands_beside_it(
        before in beside(), token in token(), after in "[ \n\t\"'`),;|]?[a-z ]{0,12}",
    ) {
        // Letters right after a token would belong to it.
        prop_assume!(!after.starts_with(|c: char| c.is_ascii_alphanumeric()));
        let out = redact_text(&format!("{before}{token}{after}"));
        prop_assert!(!out.contains(&token), "{out}");
    }

    #[test]
    fn a_named_secret_never_survives((text, value) in named_secret(), line in "[a-z ]{0,20}") {
        for text in [text.clone(), format!("{line}\n{text}\n{line}"), format!("- {text}")] {
            let out = redact_text(&text);
            prop_assert!(!out.contains(&value), "{text} -> {out}");
        }
    }

    #[test]
    fn redacting_twice_changes_nothing(
        (text, _) in named_secret(), token in token(), noise in any::<String>(),
    ) {
        let once = redact_text(&format!("{noise} {text} {token}"));
        prop_assert_eq!(redact_text(&once), once);
    }

    #[test]
    fn no_text_makes_the_redactor_panic(text in any::<String>()) {
        let _ = redact_text(&text);
    }
}
