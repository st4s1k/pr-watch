# A folded row lights up a little under the mouse: My PRs' rows and the long lists' one-line rows

On 2026-10-09, the maintainer asked for subtle hover highlighting on collapsed rows via a browser mockup, and picked variant B. Mockup: ~/.pr-watch-dev/mockups/specs/rowhover-accepted.html (open it and hover; column B), shot
~/.pr-watch-dev/mockups/specs/rowhover-accepted.png. Source: mockups/rowhover (body.html, extra.css).

## What you see
- Mouse over a folded My PRs row: a faint wash under the whole row, 6 px in from the surface's sides, with the
  row's 8 px corners. The › before the title turns from grey to the text colour. The pointer is a hand.
- The faint lines over and under that row fade while it is hovered.
- An opened card does not change. A lit card (a link's blue edge, ui/cardfocus/) keeps its own look.
- Every theme: the wash is the theme's text colour at 5 % (no new token).

## Values (mockups/rowhover/extra.css, .rh-b)
```css
.minecard:not(.open) > .top { cursor: pointer; }
.minecard:not(.open) > .top > .caret { inset: 1px 6px; transition: background-color .12s; }
.minecard:not(.open) > .top:hover > .caret { background: color-mix(in srgb, var(--text) 5%, transparent); }
.minecard:not(.open) > .top:hover .mcar { color: var(--text); }
.band.mine > .minecard:not(.open):hover::before, .band.mine > .minecard:not(.open):hover + .minecard::before { opacity: 0; }
.minecard .mcar { transition: color .12s; }
```
Where: ui/minerow/minerow.css (the row) and ui/hairline/ (the lines). Check the keyboard focus ring
(`.caret:focus-visible`) still shows with the new inset.

## The long lists' one-line rows (ui/bandfold/, `.onerow`)
On 2026-10-09, the maintainer extended hover highlighting to one-line rows too. They open a card on a click and already show a hand. Same
wash, same 6 px inset and 8 px corners, same fading lines (`#prs > .band > … + .onerow::before` in ui/hairline/).
They have no ›. Their ::before is the line, so the wash needs its own layer (an ::after behind the text, the row its
own stacking context, as `.minecard > .top` does with z-index 0). Keyboard focus keeps its ring.

## Tests
- tests/test_pages.py: a one-line row has the wash on hover and its lines fade.
- tests/test_pages.py: a folded row's caret has the wash on hover and the › the text colour; an opened row has
  neither; the hovered row's line and the next row's line are hidden.
