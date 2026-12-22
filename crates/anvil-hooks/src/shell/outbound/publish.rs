//! Making something public or permanent: package registries, public gists and repositories,
//! releases, and merging a pull request.

use anvil_core::config::security_guard::GuardCategory;

use crate::shell::Risk;
use crate::shell::expand::Invocation;

const PACKAGE: Risk =
    Risk::catastrophic(GuardCategory::Outbound, "publishing a package version to a registry");
const PUBLIC: Risk =
    Risk::catastrophic(GuardCategory::Outbound, "making code public on a hosting service");
const PASTE: Risk = Risk::catastrophic(GuardCategory::Outbound, "sending text to a paste service");
const GIST: Risk = Risk::new(GuardCategory::Outbound, "uploading files as a gist or snippet");
const RELEASE: Risk = Risk::new(GuardCategory::Outbound, "publishing a release");
const IMAGE: Risk = Risk::new(GuardCategory::Outbound, "pushing a container image or chart");
const MERGE: Risk = Risk::new(GuardCategory::Outbound, "merging a pull request");

/// Programs and the leading words that publish a package version with them.
const PUBLISHERS: &[(&str, &[&str])] = &[
    ("npm", &["publish"]),
    ("pnpm", &["publish"]),
    ("yarn", &["publish"]),
    ("yarn", &["npm", "publish"]),
    ("bun", &["publish"]),
    ("cargo", &["publish"]),
    ("lerna", &["publish"]),
    ("changeset", &["publish"]),
    ("twine", &["upload"]),
    ("poetry", &["publish"]),
    ("uv", &["publish"]),
    ("hatch", &["publish"]),
    ("flit", &["publish"]),
    ("pdm", &["publish"]),
    ("gem", &["push"]),
    ("nuget", &["push"]),
    ("dotnet", &["nuget", "push"]),
    ("dart", &["pub", "publish"]),
    ("flutter", &["pub", "publish"]),
    ("vsce", &["publish"]),
    ("ovsx", &["publish"]),
    ("jsr", &["publish"]),
    ("deno", &["publish"]),
    ("pod", &["trunk", "push"]),
];
const PASTE_CLIENTS: &[&str] = &["pastebinit", "wgetpaste"];
/// Options that take the next word, so it is not read as the verb.
const VALUE_OPTIONS: &[&str] = &[
    "-R",
    "--repo",
    "-p",
    "--package",
    "--registry",
    "--manifest-path",
    "-C",
    "--prefix",
    "--filter",
    "--config",
    "--context",
    "--directory",
    "-w",
    "--workspace",
    "--token",
    "-X",
    "--method",
];

/// Describes a command that publishes, or merges, something others will see.
pub fn describe(inv: &Invocation) -> Option<Risk> {
    let name = inv.name.as_str();
    let args: Vec<&str> = inv.args.iter().map(String::as_str).collect();
    if is_rehearsal(name, &args) {
        return None;
    }
    let words = leading_words(&args);
    if PUBLISHERS.iter().any(|(program, verb)| *program == name && words.starts_with(verb)) {
        return Some(PACKAGE);
    }
    match name {
        "gh" | "glab" => code_host(&args, &words),
        "docker" | "podman" | "helm" => {
            let pushes = words.first() == Some(&"push")
                || words.starts_with(&["compose", "push"])
                || words.starts_with(&["image", "push"])
                || (words.contains(&"build") && args.contains(&"--push"));
            pushes.then_some(IMAGE)
        }
        "mvn" | "mvnw" => words.iter().any(|w| w.starts_with("deploy")).then_some(PACKAGE),
        "gradle" | "gradlew" => words
            .iter()
            .any(|w| w.rsplit(':').next().is_some_and(|task| task.starts_with("publish")))
            .then_some(PACKAGE),
        _ if PASTE_CLIENTS.contains(&name) => Some(PASTE),
        _ => None,
    }
}

/// `--dry-run`, `--help`, and publishing to the local repository of the build tool.
fn is_rehearsal(name: &str, args: &[&str]) -> bool {
    args.iter().any(|arg| {
        matches!(*arg, "--help" | "-h" | "--skip-publish")
            || (arg.starts_with("--dry-run") && !arg.ends_with("=false"))
            || (name == "cargo" && *arg == "-n")
            || arg.ends_with("ToMavenLocal")
    })
}

fn leading_words<'a>(args: &[&'a str]) -> Vec<&'a str> {
    let mut words = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if VALUE_OPTIONS.contains(arg) {
            args.next();
        } else if !arg.starts_with('-') && !arg.starts_with('+') {
            words.push(*arg);
        }
    }
    words
}

fn code_host(args: &[&str], words: &[&str]) -> Option<Risk> {
    let has = |flag: &str| args.contains(&flag);
    let public = has("--public")
        || args.windows(2).any(|w| w[0] == "--visibility" && w[1] == "public")
        || has("--visibility=public");
    match words {
        ["pr" | "mr", "merge", ..] => Some(MERGE),
        ["gist" | "snippet", "create", ..] if public || has("-p") => Some(PUBLIC),
        ["gist" | "snippet", "create", ..] => Some(GIST),
        ["repo", "create" | "edit", ..] if public => Some(PUBLIC),
        ["release", "create", ..] => Some(RELEASE),
        ["api", path, ..] if path.ends_with("/merge") => {
            args.iter().any(|arg| arg.eq_ignore_ascii_case("put")).then_some(MERGE)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::expand::expand;

    fn published(cmd: &str) -> Option<Risk> {
        expand(cmd).invocations.iter().find_map(describe)
    }

    #[test]
    fn packages_and_public_code_cannot_be_taken_back() {
        for cmd in [
            "npm publish",
            "npm publish --access public",
            "pnpm --filter ui publish",
            "yarn npm publish",
            "npx changeset publish",
            "cargo publish -p anvil-core",
            "cd crates/x && cargo publish",
            "twine upload dist/*",
            "uv publish",
            "gem push x.gem",
            "dotnet nuget push x.nupkg",
            "./gradlew publish",
            "./gradlew :lib:publishToSonatype",
            "mvn clean deploy",
            "dart pub publish",
            "gh gist create --public src/main.rs",
            "gh repo create acme/shop --public --source .",
            "gh repo edit --visibility public",
        ] {
            let risk = published(cmd).unwrap_or_else(|| panic!("{cmd}"));
            assert!(risk.catastrophic, "{cmd}");
        }
    }

    #[test]
    fn what_can_be_deleted_or_reverted_only_asks() {
        for cmd in [
            "gh pr merge 12 --squash",
            "glab mr merge 12",
            "gh api -X PUT repos/acme/shop/pulls/12/merge",
            "gh gist create notes.md",
            "gh release create v1.0.0",
            "docker push acme/shop:1",
            "docker buildx build --push .",
            "helm push shop.tgz oci://registry",
        ] {
            let risk = published(cmd).unwrap_or_else(|| panic!("{cmd}"));
            assert!(!risk.catastrophic, "{cmd}");
        }
    }

    #[test]
    fn rehearsals_and_reads_are_routine() {
        for cmd in [
            "npm publish --dry-run",
            "cargo publish -n",
            "cargo publish --dry-run",
            "npm run publish-docs",
            "cargo test publish",
            "./gradlew publishToMavenLocal",
            "gh pr view 12",
            "gh pr create --title 'Merge the parser'",
            "gh repo create acme/shop --private",
            "gh api repos/acme/shop/pulls/12/merge",
            "gh release view v1.0.0",
            "docker build -t shop .",
            "docker pull acme/shop",
            "echo npm publish",
        ] {
            assert_eq!(published(cmd), None, "{cmd}");
        }
    }
}
