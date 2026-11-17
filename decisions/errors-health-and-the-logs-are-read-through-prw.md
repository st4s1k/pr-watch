---
name: errors-health-and-the-logs-are-read-through-prw
date: 2026-10-30
section: how-we-build
state: in force
---

# Errors, Health and the logs are read through prw (prw, 2026-10-30).

An error is one record in pr-watch.db per
distinct cause (the source, the repo and the message without its numbers, ids and times). A repeat counts up and keeps
the newest words; secrets are blanked out before anything is kept. It is announced when it first happens, and again as
"still failing" every `errors.still_failing_minutes` (30; 0 never) until acknowledged. It is announced as "works
again" once it stayed fixed 10 minutes. Outside the working hours, or with Notifications off, only a critical one is
announced, and none while shut down. An acknowledged error quiet for an hour comes back (`back`) when the same cause
happens again. Any session or the app reports with `prw report "<what>" [--pr <repo> <pr>] [--detail <text>]`; the
caller is "reported by". `prw health` answers "PR Watch: green" or one line per problem (exit 1); `--json` carries
`version`. The Activity and Logs sheets read the logs and the db (`GET /api/activity`, `/api/logs`). `prw events
--follow` is the stream tools read, one versioned JSON line per move, error and session event. The support bundle is a
zip with the secrets blanked.
Why: the item "The check loop inside prw serve" part 2 (the maintainer, 2026-10-30). Every part reports into Errors,
and the dev tools read these through words, not files (DECISIONS "PR Watch's public interface").
