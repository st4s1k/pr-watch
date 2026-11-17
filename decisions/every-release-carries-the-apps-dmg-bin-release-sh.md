---
name: every-release-carries-the-apps-dmg-bin-release-sh
date: 2026-09-26
section: how-we-build
state: in force
---

# Every release carries the app's DMG: `bin/release.sh` builds it on the maintainer's Mac and attaches it (with its `.sha256`) before it publishes the release; the GitHub Actions workflow builds it again on a macOS runner and replaces it, signed when the Developer ID secrets are set. An app install sees a release only once both files are there.

Why: the repo's Enterprise host may have no GitHub-hosted macOS runners, and a release without a DMG leaves every
app install without its update.
