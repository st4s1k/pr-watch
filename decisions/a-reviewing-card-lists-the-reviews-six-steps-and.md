---
name: a-reviewing-card-lists-the-reviews-six-steps-and
date: 2026-10-09
section: product
state: in force
---

# A reviewing card lists the review's six steps and what it did, live, from the pass's own files; a private review's too.

Under "Reviewing · 3/6 Code": each step with its mark (a check mark for done, a spinner, · for
waiting, a dash for skipped). Each also shows what it does (for a skipped one, why) and its action count. Then "What
the review did · N actions" folded, its rows (step, what, why, ×). A skipped step's bar segment is grey. When the
pass ends: one line, "✓ Reviewed in 6 min · 6 steps · 61 actions" (for a skipped step, "4 steps done, 2 skipped")
with "What it did" at its right. There are no step lines and no table until the PR's next pass. On a My PRs card it
is the Review part's last line. "What it did" opens a panel over the page, as Logs does. It has every step on the
left and the picked step's every row on the right, in the order they ran, bookkeeping faint, no "N more". Only that
pane scrolls. The up and down arrow keys pick a step. The loop keeps the counts and rows in
`<status>.steps.json`, `--final` the finished steps with every row (also with no lock). A private review has no
lock. Self-start writes its status file and starts the loop with none (Lock, Comments and Verdict skipped: "a
private review: …"). Its session may write that one file. Self-end keeps the finished steps. Nothing of it goes to
GitHub. Mockup: `~/.pr-watch-dev/mockups/specs/cardsteps-accepted.png`.
Why: the maintainer: "it's also weird that I don't see the review steps in the UI except some colored pills", then
"yep" to the mockup.
The finished card's line and panel (2026-10-09), six step lines and a 4-column table of 61 actions on the card. The
maintainer: "I still hate this", then A (mockups/reviewdid) and the panel D (mockups/whatitdid3): "I wanna be able
to see all the steps if I need to, no more and N ... more". The page grows 13 KB (the panel, its CSS, the card's
line): `dashboard_bytes` raised by that much.
The window keeps every run of the PR (`bin/reviews/runs.py`, one file per run, 200 per PR at most) and picks one from
its header. It opens on the newest run with findings (2026-10-21, "yes, queue it"). `dashboard_bytes` raised again,
to 1,162,858: about 6 KB for the dropdown, its CSS and its tour stop, the rest what earlier items had added. On a
phone the pick is the system's select, the one exception to "every select
is ours" (`test_no_list_of_the_systems_is_left` names that file).
Then (2026-10-22): on an opened card of others' PRs the finished line and the stages' result merge into one review
line, "Approved · eae8a23 · yesterday 11:17 · 3 min, 4 steps, 26 actions". Also "What it did ›" moves into the row
of links under it (Review now, What it did ›, ⋯). A running review keeps its step lines; My PRs cards keep theirs.
Why: the maintainer chose mockup B, 2026-10-22: "b" (`~/.pr-watch-dev/mockups/review-band/b.png`).
Then (2026-10-26): a running card's byline says only "Reviewing", and its step list's running row says "working"
with no count; see "A PR card shows its review's stages".
