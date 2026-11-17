---
name: every-session-pr-watch-starts-runs-with-claude
date: 2026-10-15
section: how-we-build
state: in force
---

# Every session PR Watch starts runs with Claude Code's attribution off.

Its `--settings` holds `attribution:
{commit: "", pr: "", sessionUrl: false}` (core/claudesettings.py, through the review hook's settings and the guard's).
So no commit gets a Claude trailer and no PR a "Generated with Claude Code" line. pr-implement and pr-fix say it too,
at their commit and PR steps, since a skill's words win over Claude Code's default. The session you open yourself
(Start in my session) is not PR Watch's, so your own settings apply.
Why: 2026-10-15, a service repo's PR #107 was opened with "🤖 Generated with Claude Code" as its last line. The
maintainer: "this is unacceptable".
