---
name: my-prs-switches-are-one-flow-review-fix-push-merge
date: 2026-10-07
section: product
state: in force
---

# My PRs' switches are one flow: Review, Fix, Push, Merge; Auto-rebase stays by the title.

The title and its count
on one line, never wrapped, Auto-rebase at its right end. Under the summary line, in a soft inset, sit Review (Private
review), Fix (Auto-fix), Push (Auto-push) and Merge (Auto-merge). Each is a slim switch with its name under it. The
line between two switches that are on is green, else dashed grey. Push shows greyed and cannot be turned while Fix is
off (it replaces "shows while Auto-fix is on"); Merge does not depend on Push. A step's name shows its "?" words on
hover and focus. On a phone one step per row, the lines vertical. Each switch keeps its config key, its settings.log
line and what it does. The summary line no longer says what Auto-rebase pushes (its "?" does).
Why: the maintainer (2026-10-07), on four switches squeezed beside the title ("Auto-/rebase" and "My/PRs" wrapping):
"need a better layout for these controls ... give me some options, maybe even a different toggle style", then "B: The
flow".
Then (2026-10-09) the flow sits in one row as a stepper. It has four equal columns, each switch with its name centred
under it on one line, no words under the names (here and stacked). The switches are on one level, with the line
between two running from one switch's edge to the next one's. A name's hover and focus show its "?" words. Below 560
px it stacks, one step per row. Why: at a band about 600 px wide the words wrapped onto 2 or 3 lines. The steps sat at
uneven heights and the lines were stubs. The maintainer: "I don't like how this looks", "A" to the stepper, then "no
need for those hints under the names, make the names hoverable as tooltips".
Then (2026-10-09, later) the row holds down to a 300 px window. Below that it stacks. The page keeps 16 px each side,
so the flow's own limit is 268 px (`@container (max-width: 267px)`); every phone keeps the row. Its CSS and JS say why
267 px. The page grows 311 bytes, `dashboard_bytes` raised. Why: in a 546 px window the flow stood one switch per row.
The maintainer: "I think this doesn't need to be vertical so soon anymore", then "yes queue it" to
~/.pr-watch-dev/mockups/specs/flowrow-accepted.png, where a 320 px small phone keeps the row.
Then (2026-11-14 20:05): the card's title line says "private reviews" only, with no "nothing goes to GitHub". The
fold's act words, Push and Mark it ready on GitHub, are blue words in the owner cell, as Start a fix session is. A
disabled switch is grey, so Auto-push is never bright green while Auto-fix is off. Why: the maintainer picked A for
[app-ux-6], blue words, over small boxes, which make each row 8 px taller.
