---
name: a-default-choice-in-settings-says-what-it-is
date: 2026-10-06
section: product
state: in force
---

# A Default choice in Settings says what it is: "Default (Opus 5.5)", "Default (high)", "Default (Full review)".

Claude Code's own model and effort are read, never written. They are read the way Claude Code picks them. First the
env (`ANTHROPIC_MODEL`, `CLAUDE_CODE_EFFORT_LEVEL`, from settings.json's "env" or the process). Then `model` and
`effortLevel` in its settings.json. Else the model comes from a background session's transcript. That is one run on
Claude Code's own model, else one on Opus, never one on Sonnet (it says nothing of the default). With none known, the
choice shows "Default (Claude Code's)" (bin/reviews/claudedefaults.py; GET /api/config reads it,
dashboard/settingsread.py).
Why: on 2026-10-06, the maintainer wanted the resolved default shown in parentheses next to Default.
The model list's Default reads "Default (recommended)" in the box, as /model says it. Its version and line show in the
open list ("Opus 5.5 · Best for everyday, complex tasks"). The efforts keep "Default (High)". Every model has its
version and line there, each known, not guessed. The model a session PR Watch started on it ran with comes first. Then
comes Claude Code's own cache (`additionalModelOptionsCache` in .claude.json), then bin/reviews/models.py TABLE,
shipped with each release. There is never a network call, per the maintainer's approval to queue both on 2026-10-15.
