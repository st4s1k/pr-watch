---
name: two-tools-prw-reviews-others-prs-dlvr-delivers-yours
date: 2026-12-01
section: how-we-build
state: in force
---

# Two tools, kept apart in the code: `prw` reviews, `dlvr` delivers (2026-12-01).

`prw` (PR Watch) is the review tool. It reviews other people's PRs and does the private review of your own work, with
the same queue engine. `dlvr` is today's `prw` binary under a new name. It holds My PRs and My tickets. Both are
command lines for sessions and hooks only, never for the window. We build it by renaming today's `prw` to `dlvr` and
adding a small new `prw` crate for review sessions.
A test holds the border. No crate of one part depends on a crate of the other. The shared crates serve both. They are `core`,
`pr`, `sessions`, `jira`, `usage`, `settings`, `errors`, `chat` and `guard`.
Why: the maintainer, 2026-12-01, said "keep pr watch cli true to its name", then "move prw and rename what's left". The maintainer
picked the name `dlvr`. The app's own name is a separate topic (app-name) and stays editable in settings.
