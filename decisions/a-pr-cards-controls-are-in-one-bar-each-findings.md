---
name: a-pr-cards-controls-are-in-one-bar-each-findings
date: 2026-10-06
section: product
state: in force
---

# A PR card's controls are in one bar; each finding's two on one row under it.

The bar sits under the
card's title and fact lines, above its folds and findings. On a My PRs card it is the opened row's last line, under
its findings and its status line (`mockups/card-structure`). Its Auto-fix and Auto-push at its left. At its right the
main button (Review now, Queued, Go first, Approve or Stop), Copy all as prompt and Send all to my session. Then ⋯
with the rare ones (Open or Reopen terminal, Export, End session). The menu floats over the card, opens upward near
the window's bottom, closes on Escape, a click outside or Tab. The arrows move in it. No button stays on the title
line, in the session's fact line or at the foot. A folded My PRs card shows none (its first line opens it). Each
finding: its text, then in its fold its fix and one row. In the row, who was told (or Send to my session) at the left,
muted. Its mark and Copy as prompt at the right. A teammate's comment the same, under its comments. A line's own
buttons stay on it (the channel box's Copy and Close, the telling line, the behind-main line). The page grows about 9
KB (the bar, its menu, the session line's module): tests/architecture.json's dashboard_bytes raised.
Why: the maintainer (2026-10-06), on a repo's card: "buttons are all over the place", then (2026-10-07): "I'd like
to see controls on top of the card"; then (2026-10-08) of the card-structure mockup, the buttons last on My PRs:
"build it to card-structure.png".
Then (2026-10-22): an opened card of others' PRs ends with one row of links in normal weight under its review line.
The links are Review now, What it did ›, then ⋯ at the right. The card is one rounded surface; its body starts under
the title text, after a faint divider. The page grows about 8 KB (the review line's module and style, the tour stop,
the card's markup): `dashboard_bytes` raised.
Why: the maintainer chose mockup B, 2026-10-22: "b" (`~/.pr-watch-dev/mockups/review-band/b.png`).
