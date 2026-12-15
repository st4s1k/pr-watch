---
name: pr-watch-lite-is-a-separate-dmg-for-pr-reviews
date: 2026-12-15
section: product
state: in force
---

# PR Watch Lite is a separate DMG for PR reviews only (2026-12-15).

PR Watch ships a third edition named `PR Watch Lite`. It builds with the cargo feature `lite`. Each release attaches `PR-Watch-Lite-vX.Y.Z.dmg` and `PR-Watch-Lite-vX.Y.Z.zip` beside the standard and developer builds.

Lite uses bundle ID `dev.prwatch.lite` and installs as `PR Watch Lite.app`. Its updater reads `PR-Watch-Lite-<tag>.zip` and `.dmg`. Cargo features `lite` and `dev` cannot be enabled together.

Lite keeps only PR reviews for others. It includes `Reviews`, `Review queue`, `Repos`, `Detail`, `Chat`, `Sessions`, `Logs`, `Activity`, `Errors`, `Recent`, and the full `Usage` pane with its chart and pace gate.

Lite hides and disables `My PRs`, `My tickets`, Jira sign-in and settings, Auto-fix, Auto-push, and ticket auto-implementation. Those background loops do not run in Lite.

Why: On 2026-12-15, the maintainer asked for a Lite edition without ticket automation and only for PR reviews on others' PRs. They picked "different DMG and only PR reviews".
