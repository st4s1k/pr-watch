---
name: one-caret-for-every-fold-a-prs-row-that-opens-a
date: 2026-10-12
section: product
state: in force
---

# One caret for every fold; a PR's row that opens a card is one button, and its link is "#97 ↗".

Every fold
has the same caret before its words. It is a chevron 14 px in an 18 px column, › folded, turned down open. It is grey
before a band's name and a PR row's title, the text's colour while the row is under the mouse. Before a fold's
words it takes their colour, blue in a card. A `<details>` draws it before its summary on every page, never the
browser's marker (`ui/caret/`, the first of the components' styles). Every menu has the dropdowns' one drawn ⌄ after
its value, the session picker too. A long band's line, its opened card and My PRs' row open or fold on a click
anywhere, the title too. Each has one button behind its words, with `aria-expanded`, for the keys and a screen reader;
no link sits inside a button (`prRow.button()`). The title is plain words on every PR card; the
PR's link is its number, "#97 ↗", in its column after the title (since 2026-10-17, below). Escape folds the card
opened last while the focus is not in a field (`ui/foldlast/`). The pager's ‹ ›, Next › and the Settings sidebar's ›
stay. The page grows about 7 KB (the caret, Escape's fold and their notes): `dashboard_bytes` raised to 1004664; the
base was 1 KB over already.
Why: the maintainer, 2026-10-12, on an opened card in Author's turn: "it is unclear how to collapse the card back
to one line after I've expanded it, cause before the title was unclickable, now it opens a PR", then "analyze all
carets and their consistency", and "caret lgtm" to column A of mockups/carets.
One exception: the Not ready fold's caret is amber, green when ready.
Then (2026-12-08): a PR's number link names its repo, "ledger #203 ↗", the form History and Merged today already
use. Under 560 px the link moves to the row's second line, beside the state, so the title reads whole. The title
stays plain words, and the link stays the only link in the row. Why: on 2026-12-07 the maintainer saw two PRs of one
ticket with one title and asked why both had the same name. Only the grey second line named their two repos. Dev
chat pick, maintainer away, topic second-ux-sweep, panels 3A and 5B of its mockup sheet.
