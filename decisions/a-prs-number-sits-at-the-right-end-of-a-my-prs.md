---
name: a-prs-number-sits-at-the-right-end-of-a-my-prs
date: 2026-10-13
section: how-we-build
state: in force
---

# A PR's number sits at the right end of a My PRs card's title line, and in the grey line under the title on others' PRs

. A one-line row is the caret, the title, "#97 ↗" (62 px, tabular figures, the same in every band so the numbers
line up). Then come the repo's name (84 px, cut only past it), the state and the time. A two-line row and an opened
card put "#97 ↗" on the title's line, in the same 62 px. The line under the title has no number ("ledger · 332
lines"). A narrow band keeps the title, then the number, and leaves the repo out. A ticket's key link takes the PR
link's look, with the key muted and the arrow 11 px in blue.
Was: A PR's number sits in a column of its own right after the title, on every PR row and card.
Why: the maintainer, 2026-10-13: "would be nice PR links to be in a column" (mockups/pr-number-column, panel C, the
number first), then 2026-10-17: "the column should be after the title", "I want a separate column after the title here
too", "and in this view", "the same style for arrow links as for github, blue, in tickets". The page grew 243 bytes,
then 454 more: `dashboard_bytes` raised by that much.
Then (2026-10-24): others' PRs have no number column: "#97" sits in the grey line under the title (see "Others' PRs
are two-line rows like GitHub's"). My PRs' cards keep the column.
Then (2026-10-26) My PRs cards (PR and ticket) drop the state and time columns beside the title. The title has its own
line, two at most, then "…". The state is under it at the same left edge. Then comes the meta line. "#162 ↗" sits at
the right end of the title line, over the time. The card is about 40 px taller. The 62 px number column goes, and
numbers now line up at the right edge. Why: the maintainer, 2026-10-26, asked "How much room should a card's title
get?": "3: title on its own line" (mockups/card-type-roles/title-room.png, row 3).
