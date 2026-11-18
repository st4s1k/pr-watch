# The review's lock shows its questions, its broad search and its limits (2026-10-09)

Accepted: ~/.pr-watch-dev/mockups/specs/lockqa-accepted.png (as posted on api #92, review 48076, opened) and its exact markdown
specs/lockqa-accepted.md. The maintainer: "I want to be able to communicate the AI algorithm and thinking for the
author, for transparency, so that they would understand what is happening and why", then on #92: "something like
that". Replaces the dropped "time chart and a log" item (parked/lockbody-log.item; its spec specs/lockbody-log.md
is superseded): an action log shows keystrokes, not thinking, and grows with every review.

## What the author sees

Finished (as specs/lockqa-accepted.md):
1. `### 🟢 Reviewed <sha> · nothing to fix` (🔴 "· N comments" when it posted any; the short sha autolinks).
2. The emoji progress bar, "5 steps done, 1 skipped · 2 min".
3. A blank line, then `*Finished 11:53 UTC (14:53 GMT+3)*`, italic, normal size, left (cardread's LOCK_UPDATED and
   anything reading "Finished" keep working).
4. One fold, open once the pass ended (closed while it runs), `<b>What the review checked</b> · 8 questions, 18 files, its limits`, holding:
   - **Checked on purpose**: each question the review set itself, `✅|❌ **question** · <source>` and its one-line
     answer under it. Sources: "AC n", "ticket", a requirement's name ("latency"), "the change", "always". A ❌
     answer says why in one line and points to its comment.
   - **Searched broadly**: "Read all N changed files, M lines, for anything else: found nothing new" (or "found K:
     see the comments"); then what happened to earlier comments.
   - **Not checked**: ⚪ one line each, what the review did not do or could not see.
   - A "How this review works" fold, closed when this fold is there, open when it is not: the six steps, as in the accepted markdown.
   Nothing else: no action log, no counts of actions, no bookkeeping, no links to files.

Running: the same shape: `### 🟡 Reviewing · step 3 of 6, Code`, the bar with the step's words, a blank line,
`*Updated 11:52 UTC (14:52 GMT+3)*`, then the fold "What the review is checking" with the questions so far, ⏳ on
the open ones and "Checking now: …" on the current one (shown at step 2 already, before any answer exists).

## Where the questions come from (the review writes them; never rebuilt afterwards)

skills/pr-review/SKILL.md:
- Step 3 (read the ticket): before reading the code, write the questions this change must answer: one per
  acceptance criterion and per explicit ask, each with its source.
- After reading the diff: add the questions the change itself raises (concurrency, transactions, tenancy, tests,
  contracts…), source "the change"; and the standing ones (CI green on this head, earlier comments answered).
- Step 4: answer each one from the code as it goes, one line, with what decided it; a suspicion is answered only
  once checked (never shown as an accusation halfway; the existing rule).
- Before the verdict: the broad-search line and the "not checked" lines.
- The record (step 8: "Ticket vs PR", "Checked and clean") already holds most of this at the end; the questions are
  that table written first and filled as the review goes.
A small helper the session calls (like start-pass/end-pass), e.g. `review-plan.py ask|answer|searched|limit`,
writes them into the pass folder (`<status>.plan.json`); bin/review-status.py reads it for the body. The why hook
and the allowed list stay as they are (it is pr-watch's own script).

## Where

skills/pr-review/SKILL.md (steps 3, 4, the verdict), a new bin/review-plan.py, bin/review-status.py
(running_body(), final_body(): the new shape; the "What the review did" fold, actions_fold() and the per-step tables
go from the lock), bin/reviewsteps.py (headline words), bin/reviewactions.py keeps card_did() for the dashboard
only. DECISIONS.md: "A review shows on the PR what it did" becomes "the lock shows the review's questions, its broad
search and its limits" (the maintainer, 2026-10-09). Private reviews (no lock) keep their card; the same questions
can show there later (not this item).

## Tests

- A finished body: heading, bar, blank line, italic "Finished …", one open fold; inside, the three headings in
  order and the "How this review works" fold; no "actions", no "bookkeeping", no file links.
- review-plan.py ask/answer/searched/limit round-trips into the body; a ❌ answer carries its comment's link.
- Running at step 2 with three asked questions: all ⏳, the current one "Checking now: …".
- cardread's LOCK_UPDATED still reads the running time.
