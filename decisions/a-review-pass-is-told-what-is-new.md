---
name: a-review-pass-is-told-what-is-new
date: 2026-11-18
section: reviews
state: in force
---

# A review pass is told what is new: `since:`, each new word with its link, and a teammate's rebase change (2026-11-18).

A pass on others' PRs takes up only what changed since the last pass, and never decides an old point again. `prw review
start-pass` prints a `since:` line and one line per new word, at most 10, then "and N more". After a teammate's
rebase with no patch change, it prints what git range-diff found. A word that lands while a pass runs is news for the next pass,
unless that pass was shown it (`read pr`, `review threads`) and ended with `end-pass`, not `--no-mark` (2026-12-13).
PR Watch logs why each pass was queued.

Why: the maintainer, 2026-11-18, wants every change on a PR to start a pass that looks only at new points. The dig
found passes told only who acted. On auth#301, pass 4 decided five threads again that pass 3 had decided. The fix
ef4fe95 dropped a reply that lands mid-pass, and its cause was never shown in a log. The maintainer said "ok" to
undoing that part and to the cap of 10.
Then (2026-11-18 16:11): any change to the PR starts a pass. That includes another reviewer resolving a thread, and a
rebase that clears a conflict with main. A bare approval with no text still makes none. The maintainer said yes on
orders#208, where jordan-park's resolved threads and Lena's rebase started nothing.
