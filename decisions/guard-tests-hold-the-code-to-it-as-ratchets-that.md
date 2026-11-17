---
name: guard-tests-hold-the-code-to-it-as-ratchets-that
date: 2026-10-03
section: how-we-build
state: in force
---

# Guard tests hold the code to it, as ratchets that only go down

(`tests/test_architecture.py`, baseline in
`tests/architecture.json`). They cover the lines of the big files, `gh` started outside `core/github.py`'s `gh_run`,
and the time read outside the clock. They cover colour values outside the tokens, the dashboard's always-loaded code,
and a repo's language or a team's ticket key named in shipped files (`tests/agnostic.py`). A new source file stays
within 400 lines; components reach the server only through `ui/api.js`, one per file, no shadow DOM, htm's `${…}`
only. The big files (index.html, server.py, prwatch.py, background.py) only shrink. What an item touches moves out
when that is reasonable. The move-outs are queue items, one component or module each, parents first. The `gh` and
clock counts read only the app's code. A plugin's own tests (`bin/<name>/tests/`) are left out, as `tests/` is.
Their expected words, such as `["gh", "pr", "merge", "1"]` in the guard's tests, start no `gh`.
Why: the same; a rule that no test holds drifts.
