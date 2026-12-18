---
name: one-reader-of-github-the-watchers-check-the-page
date: 2026-10-06
section: product
state: in force
---

# One reader of GitHub: the watcher's check; the page draws what the check read.

The check reads everything the
cards need (the checks' pills, locks, change requests, behind main, My PRs) once, right after its look at the repos.
It writes the cards to `<state_dir>/dashboard-cards.json` whole (`bin/cardread.py`). The page draws them the moment
the file changes (the event stream's "pr"). The dashboard never reads GitHub for the cards, only for what a press
needs at once (Approve's head, Review now's PR, Rebase now's facts). Check now refreshes everything; "data from" is
the check's time; in Manual the cards are as of the last Check now. The check is the one place that decides. The
dashboard queues no review by itself. It asks GitHub for each thing once. The cards take the reviews the look read
(counted from the look's start). The CI checks of up to 10 PRs come in one GraphQL query. The look reads its PRs side
by side (8 at once), stopping at the first failure as one after another would. Why: the maintainer: "what is reading
github and how it differs from check? isn't check reading github pr states?", then "ok" to one reader. Two readers
doubled the GitHub calls. They gave two moments of truth. The page saw a new PR of yours 2.5 min before the check.
"Review now" showed for a review already on its way. They also gave two words ("check" on the chip, "Reading GitHub…"
on the grey cover). Then the full-suite item (2026-10-06): a check read each PR's reviews twice and sent one GraphQL
query per PR (each counted against GitHub's limit). A look read its PRs one after another. Together that was 108 calls
and 4.4 s for a watcher cycle in the tests, now 83 and 3.0 s. Then (2026-11-09 16:35) before a write, the owner reads
the target as it is now. What a person did by hand wins. See "No outbox: the door is the outbox, and a write that
waits is a state of its owner's machine".

Then (2026-12-17, topic check-rounds-and-github-calls): a check ends once its facts are sent. A rebase, a push or a
session start runs on as a job of the PR's owner, one job for a PR at a time, and the next check does not act on a PR whose
job still runs. The check panel says "started" for it, not "done". A repo that does not answer within 8 s keeps its last
cards, with their age shown, and is read again at the next check. Why: 39 of the 64 rounds over 60 s that the act step
made slow had a session start or end in them, and one slow repo held up every other. The maintainer said "ok" to both on
2026-12-17 ([rounds-1], [rounds-2]). The downside: a check can read a PR while its job still runs, and on a slow day some
cards are a few minutes old.

Then (2026-12-17, topic slow-repo-1): kept cards show `read 12 min ago` in muted grey at the end of the grey line on both
lists and in Detail, with a hover showing the repo and last good read time. On narrow rows (`320 px`) the PR's own age,
author, draft, lines and ticket key leave before the age shortens to `12 min old`, and the repo link stays.
