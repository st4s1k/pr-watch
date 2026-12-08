---
name: a-pass-starts-only-if-its-switches-say-so-at-that
date: 2026-10-08
section: product
state: in force
---

# A pass starts only if its switches say so at that moment; Review now starts also with a switch off.

The start
step reads config.json again just before a pass starts, and the watcher reads it again when it writes an event
line. Switching Auto review off (a repo's, My PRs', or all) takes those PRs off the line at once, never a running
pass. Each settings.log line names who wrote it and the old and new
value. The switches are rules (next to "Settings resolve per repo and author"). They are judged for each PR's author
(`bin/autotakes.py`: the queue entry's author, else the cards' `authors.json`). A switch off leaves the PRs a more
specific rule turns back on, in line and starting. Since 2026-10-08 the Automatic review switch off is Only when you
ask for everyone, so a Review now runs with it off too (`background.active(asked=True)`). Shut down still
stops one. On Not reviewed it runs Comments only.
Why: the maintainer: "why did autoreview start in auth?" (a pass started a minute after auth's switch went off,
because the check had read the settings before). The repo switch is for the passes that start by themselves.
A Review now is asked for.
Then (2026-12-06 22:39): each PR gets its own Auto review switch in its Details view. The switch starts from the
repo, team and author rules, and once you set it, it beats them. After a review, a push or a reply starts the next
pass only when that switch is on. Review now asks whether to review once or to turn auto review on for the PR. Why:
the maintainer, 2026-12-06 22:39, "we don't need to start next review by itself with some hidden magic, but with a
user's intent". This replaces the quiz answer of 22:17 on [review-bands-2], where PR Watch started the next review by
itself in every repo.
Then (2026-12-08, details-view): Review now asks only while the PR's Auto review switch is off. The question is a
modal like Start's on a ticket, with "Review once" and "Review and turn Auto review on". `prw review-now` stays a
review once, and its `--auto` turns the switch on too. Why: with the switch on, the second answer changes nothing.
Dev chat pick, maintainer away, topic details-view.
Then (2026-12-08, built): the PR's own setting beats every rule, the Everyone rule too. Shut down and Manual still stop
every review. "Review and turn Auto review on" sends two presses: the switch on, then the same Review now. A fifth
source line, "From the Everyone rule", shows when the Automatic review switch or the Everyone rule decides. On your own
PR the value before you set it is that of private review. The card's "Starts by itself", its next-review hint and the
wait of a staged push read the PR's own value. Why: one owner of that value, so no screen promises a review that will
not start. Dev chat plan, maintainer away, topic details-view.
