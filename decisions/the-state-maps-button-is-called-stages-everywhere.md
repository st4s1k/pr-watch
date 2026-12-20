---
name: the-state-maps-button-is-called-stages-everywhere
date: 2026-10-23
section: how-we-build
state: in force
---

# The state map's button is called "Stages" everywhere (2026-10-23).

The button that opens a PR's or a ticket's
state map says "Stages". It is a small button with no chevron (it opens in place), on My tickets' rows and on My PRs
cards. The popup's title says "Stages" too. It replaces "Map ›" and the "Steps" of the jump buttons' decision. Why: the maintainer noted it shows a full state diagram rather than steps, and approved calling it Stages.
Then (2026-10-25) on a teammate's PR row, in every band, Stages sits at the right end of the title line. All rows
share one right edge, and Stages is never inside the card. A row whose card would hold nothing but Stages has no
chevron and never opens, as on My tickets. Its chevron column is kept, so titles line up. Why: asked whether Stages belongs in an empty Quiet card, the maintainer placed it on the title line without a chevron. They approved queuing as drawn in `~/.pr-watch-dev/mockups/others-stages/others-stages-*.png`.
Then (2026-10-26): the Stages button is a tinted word everywhere it shows (a PR card's control bar, a teammate's row's
line two, a ticket's). It is "Stages" in blue on a soft blue fill with a blue edge, the same height as the other
buttons, no glow, no symbol. A new `ui/button` variant `stages` is built from new tokens. They are `--btn-stages-ink`
(= `--blue`), `--btn-stages-bg` (blue 14 % on panel), `--btn-stages-edge` (blue 38 % on panel) and
`--btn-stages-hover` (blue 22 % on panel). Pictures: `~/.pr-watch-dev/mockups/stages-button/tint/tint.png`,
`~/.pr-watch-dev/mockups/stages-button/symbols/inplace/ inplace.png` (top block, tinted word only). Why: the maintainer wanted a distinct tint or symbol for Stages, then chose tint without a symbol after reviewing nine drawn icons (`~/.pr-watch-dev/mockups/stages-button/symbols/sheet/sheet.png`). An icon alone is found only by hovering it.
