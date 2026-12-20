---
name: a-session-pr-watch-starts-shows-no-suggested
date: 2026-10-22
section: how-we-build
state: in force
---

# A session PR Watch starts shows no suggested prompt.

Its `--settings` holds `promptSuggestionEnabled: false`
(core/claudesettings.py). Your own sessions keep your setting.
Why: a faint suggested prompt, such as "check CI on team-repo 120" in #120's fix session, reads as a line someone
typed or an order. On 2026-10-22, the maintainer approved turning off suggested prompts in PR Watch sessions.
