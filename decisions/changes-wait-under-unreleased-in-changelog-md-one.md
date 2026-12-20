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
Then (2026-11-17, the entry-points decision below, and the maintainer's MEMORY.md pattern). The cut writes the section to `changelog/vX.Y.Z.md` under "## vX.Y.Z · YYYY-MM-DD", takes it off CHANGELOG.md and adds one line for it under its month. CHANGELOG.md keeps its top text, "## Unreleased" and one line per release. The dashboard shows the same text as before, starting with the Unreleased section and then each file, newest first. The sections from before the first release are in `changelog/<date>.md`.
