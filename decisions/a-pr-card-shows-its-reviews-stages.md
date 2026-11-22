---
name: a-pr-card-shows-its-reviews-stages
date: 2026-10-06
section: product
state: in force
---

# A PR card shows its review's stages.

Under a card's first line (My PRs and others' PRs), five points joined by a
line. They are Next check (done "seen 15:10"). Queue (the queue's own words, done "waited 3 min"). Get code (from the
start step's clone or fetch to the Lock step: "fetching 05cea1e", "starting the reviewer", done the short head).
Review ("reading the code · step 3 of 6", done its time). Result (amber findings, green "Nothing found", red a review
whose window is open with no finished steps, meaning it stopped before its end). Done green `✓`, the current one a
blue ring with a dot, waiting hollow, each point above the line. It shows while a review waits or runs (Review now's
too). It also shows after a review on this Mac while automatic review handles the PR, until the next pass. Automatic
review handles it when sessions start, its switches are on, no limit or rule keeps it, whatever the hour
(`bin/autohandled.py`). A short pass (a failing check's, a conflict's) is no review there. A My PRs row shows it only
while its review runs, as Reviewing now's bar (look A, 2026-10-09). The card's `nextCheckQueues` and `autoHandled`,
and the Next check countdown, went with the line no row draws. What the PR waits for is the row's sentence, below. One
module builds it from what the status already has (`ui/stageline/`, with its gallery states). The start step keeps a
"preparing" mark until the session runs (`bin/preparing.py`, watched, so the card follows at once). Each session keeps
when its PR went in line. The page grows by about 11 KB (the component, its style and gallery states, the tour's
words): tests/architecture.json's dashboard_bytes raised.
Why: the maintainer (2026-10-06): "when I toggle Auto-review, no idea what's going on, what is being prepared,
what are the stages of autoreview, at what stage am I now? a line with points stages would be nice in the PR
card"; "yes" to the mockup's column B and its words.
The running Review point's ring is cut in one part per step of the review (lock.of, 6). Done blue, a skipped one
dim, the current one breathing (opacity, 1.6 s), the rest grey, and its words "reading the code · step 3 of 6". Any
other current point's ring is whole and breathes. No spinner in the stage line; with reduce motion nothing breathes.
The ring's parts are the lock bar's (cardSteps.parts). The page grows by about 2 KB, so dashboard_bytes is raised.
Why: the maintainer (2026-10-07): "this is offcenter ... the spinner, do we need a spinner there? don't we have
another way to visualize activity?", then "3 steps ring" (stagering-accepted.png, option 3). Since look A (2026-10-09)
no PR row draws the line. The stages show in Reviewing now's bar, and on a My PRs row while its review runs. A row's
review line ends with the result ("review of f467d3f · yesterday 20:02 · 2 findings"). Why: the maintainer, on
v1.132.1's Author's turn rows: "the steps design, is this what we agreed on?", then "A" and "yes" to the three-way
mockup (~/.pr-watch-dev/mockups/rowsteps/). The line's drawing went with it (its points, its ring, its gallery states):
`ui/stageline/` builds the stages and the last review's result only. The result joins the review's own words as one
run of text, in its tone. For the red one that is "stopped early", and its session then says "review ended", not
"done". It does this while automatic review handles the PR, as the Result point did. The line sits 7 px under the row
at 12.5 px, as the mockup's.
Then (2026-10-22): on an opened card of others' PRs the line reads result first, "Approved · eae8a23 · yesterday
11:17 · 3 min, 4 steps, 26 actions" ("comments only" after the result on a Comments only PR). It is the card's one
review line, so the "✓ Reviewed in …" line merges into it.
Why: the maintainer chose mockup B, 2026-10-22: "b" (`~/.pr-watch-dev/mockups/review-band/b.png`).
Then (2026-10-26): the running review card is look A2 of `~/.pr-watch-dev/mockups/reviewing-card-calm/` (`a2.png`; before it:
`current.png`). The stage bar, its labels, the meta line and the step list all start at the title column. The bar has
four equal sections: "Get ready" (Next check, Queue, Get code), "Read" (Lock, Ticket, Code), "Find" (Find, Comments)
and "Finish" (Verdict, Result). Each fills in proportion to its done steps, with green done, blue the running step,
grey to come. One label per section, the current one blue, and no line of facts under the labels: "seen 11:15 · waited
0 s · 5baf4e2" join the meta line. A problem in a step shows in the step list, not in the bar. Type is title 14 and
body 13, and the big step line at `--size-heading` (15.5): two weights, 400 and 600. One meta line, "3 actions ·
Claude Code's model · by session ef61a63e · seen 11:15 · waited 0 s · 5baf4e2 · Checks running ↗". One control row,
"What it did  Stop" (`ui/button` link variants), under it. The byline says just "Reviewing", not "3/6 Code". The
step list's running row says "working", with no count.
Why: a teammate on look A: "the bar should show general progress, not be too granular; if something is wrong at a
step, you see it below in that step, not in the bar; split the bar into sections with some steps merged into one"
(paraphrased from Russian). The maintainer: "so many font sizes and the progress bar seems out of place", then
"maybe review has too many segments", then chose A2 of two (A2 four sections, A3 three).
Then (2026-11-12 17:58, review-bar-stepper): the running review card is look C of the same folder (`c.png`). It is on
every running review, a teammate's PR and your own. One thin bar of nine equal parts with no labels, and a step list
of nine rows that names them. The first three with their facts ("seen 11:15", "waited 0 s", the head). The big step
line and the four section labels go. The bar is a part of the design system's gallery. Why: on orders #207 the four
labelled sections read as a second stepper where the card's five dots had been. The maintainer, 17:54: "wtf happened
with pr card style stepper", then on the six pictures "I like C", and picked "Everywhere, as drawn (Recommended)".
Built by the item `review-card-look-c`.
Then (2026-11-22): in the egui window a paused review's part is amber and a skipped part is drawn as a hairline. `prw` works out the nine steps (`ReviewRun`, `crates/features/cards/src/reviewrun.rs`) and the window only draws them. A running private review marks Lock, Comments and Verdict skipped from its start, as its end does. Why: the maintainer left the picks to us on 2026-11-21: "your picks on every question".
