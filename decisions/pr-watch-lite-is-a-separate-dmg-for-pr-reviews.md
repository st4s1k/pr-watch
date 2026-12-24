---
name: pr-watch-lite-is-a-separate-dmg-for-pr-reviews
date: 2026-12-15
section: product
state: in force
---

# Three DMGs ship per release, base for PR reviews, Plus for full workflow, and dev for dev tools (2026-12-15).

Was: PR Watch Lite is a separate DMG for PR reviews only (2026-12-15).

Each release builds three DMGs and ZIPs side by side.

- `PR Watch` (`PR Watch.app`, `PR-Watch-vX.Y.Z.dmg`, `dev.prwatch.app`) is the base edition for PR reviews on others' PRs only. It builds with default `plus` off (`--no-default-features`).
- `PR Watch Plus` (`PR Watch Plus.app`, `PR-Watch-Plus-vX.Y.Z.dmg`, `dev.prwatch.plus`) adds `My PRs`, `My tickets`, Jira sign-in and settings, Auto-fix, Auto-push, and ticket auto-implementation. It builds with the default `plus` feature.
- `PR Watch (Dev)` (`PR Watch (Dev).app`, `PR-Watch-Dev-vX.Y.Z.dmg`, `local.pr-watch.dev-edition`) builds with `dev` (which includes `plus`).

Base `PR Watch` keeps `Reviews`, `Review queue`, `Repos`, `Detail`, `Chat`, `Sessions`, `Logs`, `Activity`, `Errors`, `Recent`, and the full `Usage` pane with its chart and pace gate. It hides and skips `My PRs`, `My tickets`, Jira, Auto-fix, Auto-push, and ticket automation.

Each edition updates from its own asset (`Edition::App`, `Edition::Plus`, `Edition::Dev`). Keeping `plus` as a default Cargo feature keeps existing tests and `--all-features` green.

Why: On 2026-12-15, the maintainer wanted a clean reviews-only edition. They picked `PR Watch` for reviews and `PR Watch Plus` for the full workflow. That gives new users the calm reviews app first without a paid-sounding "Pro" label.

Then (2026-12-15, migration): Migration runs in two layers so no settings or history are lost. Release N ships as a bridge with `PR-Watch-Plus` beside a still-full `PR-Watch`. Its updater checks for Plus settings (`jira_site`, Jira login, `private_review`, `auto_fix`, or ticket switches) and moves those installs to `PR Watch Plus.app` on Release N+1. Base `PR Watch` also shows a one-click `Install PR Watch Plus` banner if Plus data exists on disk, catching anyone who skipped Release N.

Then (2026-12-22): The first of the two layers, the question the bridge release asked at its next update, left the code. No app since v1.448.0 can show it, and an older install asks with its own code. The notice in the reviews-only app stays.

Then (2026-12-24): All three editions also ship as binaries on Linux and Windows, not only as macOS DMGs.
Linux ships `PR-Watch-vX.Y.Z-linux-x86_64.tar.gz`, `PR-Watch-Plus-vX.Y.Z-linux-x86_64.tar.gz`, and `PR-Watch-Dev-vX.Y.Z-linux-x86_64.tar.gz` with their `.sha256` files.
Windows ships `PR-Watch-vX.Y.Z-windows-x86_64.zip`, `PR-Watch-Plus-vX.Y.Z-windows-x86_64.zip`, and `PR-Watch-Dev-vX.Y.Z-windows-x86_64.zip` with their `.sha256` files.
The updater matches each edition (`Edition::App`, `Edition::Plus`, `Edition::Dev`) on Linux and Windows just as it does on macOS.
Compiled Rust binaries (`prw-bundle` and `prw-dev run release-cut`) replace the bash and PowerShell bundling and release scripts across macOS, Linux, and Windows.
Why: On 2026-12-24, the maintainer wanted compiled Rust binaries and all three editions on every OS so PR Watch works on any system.
