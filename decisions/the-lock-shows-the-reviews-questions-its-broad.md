---
name: the-lock-shows-the-reviews-questions-its-broad
date: 2026-10-09
section: product
state: in force
---

# The lock shows the review's questions, its broad search and its limits.

Under the lock's line and stepper, one
closed fold, "What the review checked" ("is checking" while it runs). It has "Checked on purpose" (each question the
review set itself). Each shows `✅` or `❌` with a one-line answer and the link of its comment, ⏳ while open, and
"Checking now" on the first open one. It has "Searched broadly" (the changed files and lines read for anything else,
and what that found). It has "Not checked" (one line each) and "How this review works". The session writes them with
`bin/review-plan.py` (`<status>.plan.json`); a pass with none shows no fold. The list of the review's actions is not
on the PR. The card keeps it ("What it did"). It has the review's own words for each command, files read, searches and
one row for pr-watch's bookkeeping. Each row has its why as "<what> — to <why>", never a finding or a local path. The
finished lock stays shown, only the latest pass's; the dismissal says "Lock off: this review no longer holds the
merge." Spec: `dev/specs/lockqa.md` (the maintainer's tools folder).
Why: the maintainer, 2026-10-09: "I want to be able to communicate the AI algorithm and thinking for the author, for
transparency, so that they would understand what is happening and why", then "something like that" on the posted
example. An action log shows keystrokes, not thinking, and grows with every review. Before it (the maintainer): "for
transparency, for the author to understand what is being checked"; "it would be nice to see why the agent is
performing these actions, not just that it is doing them".
The lock opens (2026-10-12) with one line of plain words, never a heading or a quote. Under it is a stepper of the six
steps. Each step has a bar and a name. The bar is green when done, blue for now, amber while it waits for someone, and
grey to come or skipped (the line says why). Running: "**Reviewing** · step 3 of 6 · reading the code · 4 min";
finished: "**Reviewed** 4600d2e · 1 comment · finished 09:06 UTC". Why: the maintainer: "can we do something beautiful
there as well?", then "yes, A2 works, queue it" and "a6b". GitHub Enterprise strips SVG and images, but draws inline
math. Mockups: `mockups/lockstepper` in the maintainer's tools.
Then (2026-11-09): the stepper and an open "How this review works" fold are back; see that entry's Then of 12:50.
Then (2026-11-04), see "The review lock shows its six steps as rows from step 1": the stepper is one row per step, and
the fold has no "How this review works". Was: a stepper of six bars in one line of math, and "How this review works"
as the fold's last part.
Then (2026-11-09), the first open question is marked after its source, "· checking now", because the writing check
flags the colon of "Checking now: ". Was: "Checking now: " before the question.
Also: the questions are written by the review as it goes, never rebuilt after the fact. A reconstruction on #92 was a
mockup and was said so. Try GitHub looks by hand on a real PR's lock before queueing (PUT the review body, keep the
old one). GitHub comments turn newlines into breaks, mermaid needs its own colours, and <sub> is too small for the
time.
Then (2026-11-03): when a pass starts, it hides our earlier locks and old change requests on GitHub as outdated. It
does so right after its own lock is up. It hides only what GitHub no longer counts as our review, never a request that
still blocks the merge. Approvals, findings and reviews with no AI footer stay. Was: the latest finished lock stayed
shown, and the old app hid older ones at the next pass's end. Rust hid none. Why: on 2026-11-03 a PR still showed an
older pass's lock and dismissed request in full after the next pass. Item: rust-new-pass-hides-old-locks.
