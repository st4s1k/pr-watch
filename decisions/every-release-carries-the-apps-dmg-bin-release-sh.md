---
name: every-release-carries-the-apps-dmg-bin-release-sh
date: 2026-09-26
section: how-we-build
state: in force
---

# Every release carries the app's DMG: `bin/release.sh` builds it on the maintainer's Mac and attaches it (with its `.sha256`) before it publishes the release. An app install sees a release only once both files are there.

Why: the repo's Enterprise host may have no GitHub-hosted macOS runners, and a release without a DMG leaves every
app install without its update.

Then (2026-11-17): no GitHub Actions workflow builds the DMG again. release-dmg is disabled since 2026-11-09, after
its runs failed, and the maintainer kept it so on 2026-11-17. The DMG built on this Mac is the release's DMG, on the
github.com copy ("PR Watch's own code, queue and releases live on the personal github.com copy"). Was: the GitHub
Actions workflow builds it again on a macOS runner and replaces it, signed when the Developer ID secrets are set.

Then (2026-12-17): the workflow file itself keeps it off: no job runs unless the repo variable `RELEASE_BUILDS` is `on`. GitHub's
own switch was lost when the workflow's old runs were deleted, and the next tag would have started it.

Then (2026-12-17, topic security-tokens-updates-network): the workflow builds with a read-only token, and a separate attach job with write access attaches the files.
