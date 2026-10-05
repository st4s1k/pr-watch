# My PRs: a changed description counts as new; findings about it say so

The maintainer (2026-10-02), on billing #69: "pushed changes but still my prs show outdated suggestions". Facts:
the private review at 3e44591 (17:42) had 2 findings, both about the PR description (the finding anchored on code
lines L113 and L44); at 18:11 the description was edited with exactly the suggested text; the head stayed 3e44591, so
the watcher saw nothing new ("private review not started: already reviewed at 3e44591, nothing new since"), the card
kept both findings open, and Review now would have been refused the same way.

Build:
- For a PR of yours, a change of its title or description since the last private review is something new, as a push
  is: the next private review starts after the same quiet wait as after a push (`quiet_minutes`), and Review now is
  allowed. Keep the title/description hash in the private review's record (`self-review/<repo>/<n>.json`); a record
  without one counts as unchanged (no review of every PR at the update).
- A finding about the description (or title) says so: the review writes `where: "description"` (or "title"); the card
  shows it under "The PR description", not under a file and line; its Copy as prompt names "The PR description" in
  place of file:line and gives no steps (item "Copy as prompt states the findings": neutral, no commands).
- The re-review checks those findings against the new description (fixed / still open), as it does for code.
- Other people's PRs: unchanged (a description edit alone is not a new event there).
- Tests (fake gh): an edited body after a private review queues one (after the quiet wait) and Review now is allowed;
  an unchanged body with an unchanged head stays "nothing new"; a finding with where=description is shown under The
  PR description with the gh pr edit prompt; an old record without the hash does not trigger reviews.
