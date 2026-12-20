---
name: settings-usage-in-prw-keeps-its-state-in-pr-watch
date: 2026-10-30
section: how-we-build
state: in force
---

# Settings › Usage in prw keeps its state in pr-watch.db, and a held review names the limit (2026-10-30).

The
reading (5 min), the failed read, the units a % costs, the resume hold, what holds each kind and the day told are
notes. The notes are in pr-watch.db (`usage-plan`, `usage-per-point`, `usage-held`, `usage-waits`, `usage-told`), not
in the files of `<state folder>/usage/`. A learned % costs is learned again from the next reading of 10 % or more.
Every session starts through `prw-sessions`' `launch::start`, which refuses with the limit's sentence (your own chat
never waits). A queued review keeps a `usage` hold with its `limit` ("week budget") in its held record.
`PRW_PLAN_ADDRESS` and `PRW_PLAN_TOKEN` are the tests' stand-in. With them the secret store is never touched. Gaps for
later items: the chart, the week's series and `POST /api/usage/mine`.
Why: item "Settings and Usage in prw" part 2, following the maintainer's 2026-10-30 choice for bigger items with no releases.
