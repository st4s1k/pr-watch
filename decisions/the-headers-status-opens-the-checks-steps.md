---
name: the-headers-status-opens-the-checks-steps
date: 2026-10-20
section: how-we-build
state: in force
---

# The header's status opens the check's steps.

A click on the chip (it has a ▾) opens a panel of the check's four
steps in the order the check runs them. They are Read GitHub, Write the cards, Act on each PR, Read Jira. The
mockup's order would make "step 2 of 4" untrue. The cards are written before the acts, which read them, and Jira is
read last, in a process of its own. Each step has its seconds and its lines, and amber is what needs a look. "› each
PR" lists every PR with what changed since the last check, or "no change". The "read fresh or reused" rows are
dropped because every check reads every PR fresh. One state file, `check-steps.json`, is written by the watcher as it
goes (`bin/checksteps/`). The page's existing poll reads it, with no timer of its own. A Jira row still running two
minutes after the check's end
reads "kept the last read". The page grows about 12 KB (the component, its gallery states, the tour's stop):
`dashboard_bytes` raised.

Why: the maintainer, 2026-10-20: "what does checking... do? is it possible to click it and see a popup of checks, to
see how it progresses"; "lgtm" to the mockup `check-round`; and "ok" to dropping the fresh-or-reused rows.

Then (2026-11-26): the check's steps collapse from four to three, Read GitHub, Act on each PR, Read Jira. The old "Write the cards" step (from the Python watcher's per-PR card files) goes away. PR state updates in SQLite happen inside Read GitHub. User-facing copy in the popup drops "cards" for PRs.

Was: four steps (Read GitHub, Write the cards, Act on each PR, Read Jira). Why then, the maintainer, 2026-11-26, "why are we still calling them cards? also the step update cards in check status popup, that's a rudiment, needs rethinking", then "settle collapse steps (create an item)".
