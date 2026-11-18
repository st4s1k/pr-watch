---
name: the-state-maps-button-is-called-stages-everywhere
date: 2026-10-23
section: how-we-build
state: in force
---

# The state map's button is called "Stages" everywhere (2026-10-23).

The button that opens a PR's or a ticket's
state map says "Stages". It is a small button with no chevron (it opens in place), on My tickets' rows and on My PRs
cards. The popup's title says "Stages" too. It replaces "Map ›" and the "Steps" of the jump buttons' decision. Why:
the maintainer, "it's not only steps it's a whole state diagram", "how about simply Stage, instead of Map, like what
stage is this PR", "or stages", "ok".
Then (2026-10-25) on a teammate's PR row, in every band, Stages sits at the right end of the title line. All rows
share one right edge, and Stages is never inside the card. A row whose card would hold nothing but Stages has no
chevron and never opens, as on My tickets. Its chevron column is kept, so titles line up. Why: the maintainer, on a
Quiet card holding only Stages: "should stages be hidden in quiet? or in title", picked "Title line, no chevron", then
"Queue as drawn" on ~/.pr-watch-dev/mockups/others-stages/others-stages-*.png.
Then (2026-10-26): the Stages button is a tinted word everywhere it shows (a PR card's control bar, a teammate's row's
line two, a ticket's). It is "Stages" in blue on a soft blue fill with a blue edge, the same height as the other
buttons, no glow, no symbol. A new `ui/button` variant `stages` is built from new tokens. They are `--btn-stages-ink`
(= `--blue`), `--btn-stages-bg` (blue 14 % on panel), `--btn-stages-edge` (blue 38 % on panel) and
`--btn-stages-hover` (blue 22 % on panel). Pictures: `~/.pr-watch-dev/mockups/stages-button/tint/tint.png`,
`~/.pr-watch-dev/mockups/stages-button/symbols/inplace/ inplace.png` (top block, "Word-only, tinted"). Why: the maintainer: "I
want a special tint or even symbol for stages button", then "tint - yes, but either text or symbol"; after nine drawn
symbols (`~/.pr-watch-dev/mockups/stages-button/symbols/sheet/sheet.png`) picked "Tinted word". An icon alone is found only by
hovering it.
