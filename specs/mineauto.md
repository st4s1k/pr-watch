# Your new PRs get a private review by themselves

The maintainer (2026-10-01): "why are my PRs not being reviewed?". Of five open PRs, three had never had a private
review (billing #69, orders #147, orders #148): automatic review re-reviews only a PR reviewed once on My PRs
(`pushed_mine`, "a PR reviewed there once is reviewed again after each push"); a new PR needed Review now first.

Build:
- With automatic review on, a PR of yours with no private review yet gets one by itself, as an event ("new_mine"),
  under the same rules as the others of My PRs: after every pass on other people's PRs, it waits until you stop
  pushing, size and daily limits, working hours. A draft PR too (you review your own work before it is ready).
- Already open ones count as new once: after the update, each of your open PRs never reviewed in private gets its
  pass (in line, smallest first), not all at once.
- My PRs' Review now stays for a PR you want sooner.
- DECISIONS.md: the My PRs rule's "with automatic review on, a PR reviewed there once is reviewed again after each
  push" becomes "with automatic review on, every PR of yours is reviewed in private, and again after each push".
- Tests (fake gh): a new PR of mine queues a private pass; one never reviewed and open before the update gets one
  pass; automatic review off: none; a draft gets one; others' PRs still go first.
