---
okf_version: "0.3"
---

# Subdirectories

* [audit](audit/index.md) - Tier 2 dependency health audit across npm, PyPI, pub.dev, Maven, Cargo, and Composer: deprecated or stale packages, fetched in bounded parallel with a TTL cache.
* [lockfile](lockfile/index.md) - Resolves manifest requirements to the exact versions the lockfile pins, so OSV advisories are checked against the version actually built.
* [maven](maven/index.md) - Maven dependencies: parses `build.gradle*` and `libs.versions.toml`, and fetches metadata from Maven Central with Google Maven as fallback.
