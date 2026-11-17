---
name: changes-wait-under-unreleased-in-changelog-md-one
date: 2026-09-26
section: how-we-build
state: in force
---

# Changes wait under "## Unreleased" in CHANGELOG.md, one "### <title>" each; `bin/release.sh vX.Y.Z` cuts the release from them.

The release section is the GitHub release notes and what the update dialog shows.
Sections from before releases stay as they are.
Why: installs update per release, so people read what changed per release, not per commit.
