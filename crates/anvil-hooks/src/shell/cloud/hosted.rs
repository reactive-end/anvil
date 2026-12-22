//! Hosting, database-as-a-service, and code-host CLIs whose `delete` reaches something shared:
//! GitHub, Vercel, Netlify, Fly, Heroku, Firebase, Supabase, Cloudflare, npm, and their peers.

use anvil_core::config::security_guard::GuardCategory;

use super::{Parsed, Risk};

/// CLIs whose destructive commands are all spelled with a deleting verb near the front.
const HOSTED: &[&str] = &[
    "gh",
    "glab",
    "vercel",
    "netlify",
    "ntl",
    "fly",
    "flyctl",
    "heroku",
    "firebase",
    "supabase",
    "railway",
    "wrangler",
    "doctl",
    "neonctl",
    "neon",
    "pscale",
    "turso",
    "render",
    "hcloud",
    "linode-cli",
    "eksctl",
    "atlas",
    "cf",
    "eb",
    "ibmcloud",
    "oci",
    "scw",
    "ossutil",
];
const DELETING: &[&str] =
    &["delete", "destroy", "remove", "rm", "purge", "terminate", "delete-by-id", "bulk-delete"];
/// Words that name something regenerable or local, so removing it is routine.
const REGENERABLE: &[&str] = &["cache", "caches", "label", "alias", "extension", "codespace"];
/// How many words into the command line the verb can be (`wrangler r2 bucket delete`).
const VERB_DEPTH: usize = 4;
/// Options that take their value as the next word.
const VALUE_OPTS: &[&str] = &[
    "-R",
    "--repo",
    "-a",
    "--app",
    "-s",
    "--site",
    "--scope",
    "--project",
    "-p",
    "--project-ref",
    "--org",
    "--org-id",
    "-t",
    "--token",
    "--title",
    "--body",
    "-b",
    "-m",
    "--message",
    "--env",
    "-e",
    "--config",
    "-c",
    "--region",
    "--profile",
];

const DELETE: Risk = Risk::new(GuardCategory::Cloud, "deleting resources of a hosted service");
const DATABASE: Risk = Risk::new(GuardCategory::Database, "resetting a hosted or local database");
const UNPUBLISH: Risk = Risk::new(GuardCategory::Cloud, "unpublishing a package version");

/// `true` for the CLIs [`describe`] covers.
pub fn is_hosted(name: &str) -> bool {
    HOSTED.contains(&name)
}

/// Describes a command of the hosted CLI `name` that deletes something, or `None`.
pub fn describe(name: &str, args: &[String]) -> Option<Risk> {
    let parsed = Parsed::new(args, VALUE_OPTS);
    if parsed.dry_run() || parsed.has_flag(&["help"]) {
        return None;
    }
    let words = &parsed.words[..parsed.words.len().min(VERB_DEPTH)];
    if words.iter().any(|w| matches!(*w, "pg:reset" | "firestore:delete" | "database:remove"))
        || (words.starts_with(&["db", "reset"]) && name == "supabase")
    {
        return Some(DATABASE);
    }
    if name == "gh" || name == "glab" {
        return describe_code_host(args, words);
    }
    let deletes = words.iter().any(|w| {
        DELETING.contains(w) || w.rsplit_once(':').is_some_and(|(_, verb)| DELETING.contains(&verb))
    });
    let regenerable = words.iter().any(|w| REGENERABLE.contains(w));
    (deletes && !regenerable).then_some(DELETE)
}

/// `gh <noun> delete` and `gh api -X DELETE`; later words are search text or names.
fn describe_code_host(args: &[String], words: &[&str]) -> Option<Risk> {
    if words.first() == Some(&"api") {
        let method = args.windows(2).any(|w| {
            matches!(w[0].as_str(), "-X" | "--method") && w[1].eq_ignore_ascii_case("DELETE")
        });
        let glued = args.iter().any(|a| {
            let lower = a.to_ascii_lowercase();
            lower == "-xdelete" || lower == "--method=delete"
        });
        return (method || glued).then_some(DELETE);
    }
    let noun = words.first()?;
    let deletes = words.get(1).is_some_and(|verb| DELETING.contains(verb));
    (deletes && !REGENERABLE.contains(noun)).then_some(DELETE)
}

/// `npm unpublish`, `pnpm unpublish`, and `yarn npm unpublish`: a version others may depend on.
pub fn describe_registry(args: &[String]) -> Option<Risk> {
    let parsed = Parsed::new(args, &["--registry", "--otp", "--tag"]);
    let leading = &parsed.words[..parsed.words.len().min(2)];
    let unpublishes = parsed.word(0) == "unpublish" || leading == ["npm", "unpublish"];
    (unpublishes && !parsed.dry_run()).then_some(UNPUBLISH)
}

#[cfg(test)]
mod tests {
    use super::super::describe as describe_cloud;
    use super::*;
    use crate::shell::expand::expand;

    fn category(cmd: &str) -> Option<GuardCategory> {
        expand(cmd).invocations.iter().find_map(describe_cloud).map(|risk| risk.category)
    }

    #[test]
    fn deletions_on_hosted_services_are_risks() {
        for cmd in [
            "gh repo delete acme/shop --yes",
            "gh release delete v1.0.0",
            "gh secret delete TOKEN",
            "gh api -X DELETE repos/acme/shop",
            "gh api repos/acme/shop --method DELETE",
            "glab repo delete acme/shop",
            "vercel rm shop --yes",
            "npx vercel remove shop",
            "vercel env rm API_KEY production",
            "netlify sites:delete",
            "flyctl apps destroy shop",
            "heroku apps:destroy -a shop --confirm shop",
            "firebase functions:delete api",
            "supabase projects delete ref",
            "wrangler r2 bucket delete media",
            "wrangler delete",
            "doctl compute droplet delete 123",
            "neonctl branches delete main",
            "pscale database delete shop",
            "npm unpublish pkg@1.0.0 --force",
            "yarn npm unpublish pkg",
        ] {
            assert_eq!(category(cmd), Some(GuardCategory::Cloud), "{cmd}");
        }
        for cmd in
            ["heroku pg:reset -a shop", "supabase db reset", "firebase firestore:delete -r x"]
        {
            assert_eq!(category(cmd), Some(GuardCategory::Database), "{cmd}");
        }
    }

    #[test]
    fn reading_and_deploying_are_routine() {
        for cmd in [
            "gh pr view 12",
            "gh pr merge 12 --delete-branch",
            "gh issue create --title delete --body 'delete old rows'",
            "gh api repos/acme/shop",
            "gh search issues delete",
            "gh cache delete 12",
            "vercel deploy --prod",
            "netlify deploy",
            "fly status",
            "heroku logs -a shop",
            "wrangler deploy",
            "supabase db push",
            "npm install",
            "npm run delete",
            "npm publish",
        ] {
            assert_eq!(category(cmd), None, "{cmd}");
        }
    }
}
