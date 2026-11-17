---
name: a-folded-row-lights-up-a-little-under-the-mouse-an
date: 2026-10-09
section: product
state: in force
---

# A folded row lights up a little under the mouse; an opened card does not.

My PRs' folded rows and a long band's
one-line rows get a faint wash under the row (the theme's text at 5 %, no new token). The wash is 6 px in from the
surface's sides with 8 px corners. The faint lines over and under it fade. On My PRs the › turns from grey to the
text's colour. A lit card (a link's, Next's) keeps its own look. Both rows show the arrow, as every plain control does
(PR Watch feels like a Mac app). The one-line rows and the bands' headings lost their hand. All of it in
`ui/rowhover/`; the page grows about 2 KB (`dashboard_bytes` raised).
Why: the maintainer, 2026-10-09: "make the rows collapsed cards highlightable on hove a bit", then "go with your
pick" (look B, mockups/rowhover) and "yes, one-line rows too".
Then (2026-10-12) a long band's one-line rows have the caret too, and it turns the text's colour under the mouse,
as on My PRs.
