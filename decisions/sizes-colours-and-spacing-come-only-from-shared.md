---
name: sizes-colours-and-spacing-come-only-from-shared
date: 2026-10-22
section: product
state: in force
---

# Sizes, colours and spacing come only from shared tokens.

In the dashboard and the dev board, the tokens are CSS
variables per theme and one type scale. The scale is `--size-title` 14, `--size-body` 13, `--size-small` 12.5, and the
named sizes tiny, heading, sheet, page, big, hero and dot. A component never sets its own font size or grey. Mockups
and queued items name the tokens they use or add. `crates/prw/tests/testsuite/pages.rs`, block `page_rules`, refuses a
raw font size or a raw text colour anywhere on the page (not `dashboard/vendor/`).
Why: the maintainer, 2026-10-22, after the ticket card's font sizes differed from the rest of the app and its grey
text was low contrast: "I like shared tokens and variables in design, easy to manage consistent changes". Spacing too
(2026-10-27, "Freeze now, clean later"): the same test counts the raw px in padding, margin and gap per style sheet
(`raw_spacing`). More fails and names the lines, and fewer lowers the kept number. The full clean waits for the
ux-sweep.
Then (2026-10-30): the ux-sweep is dropped, so the full clean no longer waits for it. Looks are fixed live on the real
page after the switch ("The Rust move is ripped off like a bandaid"). Why: the maintainer, 2026-10-30, quiz: "Drop it
(Recommended)".
Then (2026-10-25) corners, tints and row states too. They get tokens by role (--radius-l/m/s, --tint-hover,
--tint-picked, --tint-lit). Every list uses one shared row-state style for hover, picked, lit and open. There is one
small-button size. The same test refuses a raw border-radius or tint outside tokens.css and a row :hover / .lit /
picked rule outside the shared style. Today's 226 raw values sit on an allow-list that only shrinks. Why: the
maintainer, after a night of hover, corner and button mismatches between lists: "how can we achieve consistency
robustly with a shared source of truth?", picked "Queue it".
Then (2026-10-25) every button is one shared component, ui/button/, whose variants (plain, primary, danger, link) and
sizes (small, normal) are set there from tokens. A part only picks a variant and a size, and a new look is a new
variant there. The same test refuses button styling anywhere else. Primary is its fill only, with no outline and no
glow. The fill stops 1 px inside, so it reads the same size as an outlined button. Why: the maintainer, after Move's
outline went through five drawings: "make sure that button is a common shared component with different styles
configurable".
Then (2026-10-26) one size per text role, and the ticket card on the PR card's parts. The ticket card showed 18, 15.5,
14, 13 and 12.5 px where the PR card shows 14, 13 and 12.5 ("wtf is this, I thought we have discussed consistency in
fonts and sizes"). So the ticket card is drawn with the PR card's title, steps and button row (mstrip, cardbar,
byline), picked "Use the PR card's parts" (`~/.pr-watch-dev/mockups/card-type-roles/fixed.png`). There are role tokens in
tokens.css (--type-card-title, --type-meta, --type-state, --type-step, --type-step-fact, --type-section, --type-body)
that card CSS reads instead of --size-*. `tests/test_architecture.py` refuses --size-* in card CSS (groupcard,
ticketgroups, ticketcard, minestrip, cardbar, prrow, minerow, minecard) except a small named allow-list, picked "One
size per text role". Why: any --size-* token passed the old test, so one role used different tokens on different
cards.
Then (2026-11-12): where a thing sits and what a button looks like is on the page of rules,
`dev/specs/design-system.md` ("The app's look has one page of rules"). The tokens stay the source of every value.
