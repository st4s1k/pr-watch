---
name: a-fix-session-closes-every-item-with-one-word-prw
date: 2026-11-10
section: product
state: in force
---

# A fix session closes every item with one word, `prw settled`, and a fixed list of outcomes (2026-11-10).

The word is `prw settled <repo> <pr> <id> <outcome> ["<why>"]`, and `<id>` is the item's id as today (h1 for a handed
change, else the comment's or finding's own id). There are four outcomes. `fixed` means code is staged and waits for
the push. `no-code` is done at once with no code. `no-change` means answered and kept as is. A change is then Left as
is, a comment gets its "not changed" note, and a review finding goes to the debate, since the review decides.
`not-mine` sets Not relevant. The word replaces `change-done`, `not-mine`, `comment` and the fix forms of `reply`. An
old word is refused with one line that names the new one. Your call is not a settle, so it keeps a word of its own,
`prw your-call <repo> <pr> <id> "<why>"`, in place of `prw comment`. The log names the outcome, so a kept dispute
never reads as a fix.
Why: on 2026-11-09 orders#190 h1 only added a reason to our reply to a reviewer who asked about `@DirtiesContext`, and
the code was kept. Yet `change-done` logged it as Fixed locally. The maintainer wants one word that matches the card's
Settled group, with a fixed list in place of free text (00:16). The four outcomes, and Your call kept apart under a
clearer name than comment, were picked at 00:22 (topic reply-only-change).
Then (2026-11-11, error 8b9670359f4a, built from the item's words, no new yes). `fixed` with nothing staged is taken
for an Agreed finding when the worktree is clean at the pushed head. No fifth outcome. `prw fixes-staged` then moves
it to Pushed, pushes nothing and ends the job, and the review reads the head again. The keep-going message to a fix
session names each item and comment it owes, and `prw open` lists only comments that wait for an answer. Why: orders
#195's fix session held an Agreed finding whose fix was pushed, and every word refused it.
