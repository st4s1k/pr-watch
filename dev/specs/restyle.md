# Restyle: PR Watch takes the dev board's look

The maintainer (2026-10-05), after the dev board's web mockup: "why does devboard spring night look nicer than the
pr-watch style?", then, on the first answer (hierarchy, colour, spacing): "it's more than that", and "the light effect
as well, shining progress bars and icons".

Reference look: `specs/restyle-devboard-reference.png` (and its page, `restyle-devboard-reference.html`). Today:
`specs/restyle-before.png` (the All tab, Spring Night, v1.72.3).

Same features, same places, same words. Nothing moves (the header and switches move in their own item,
"Notifications in the header…"); only how each part looks changes. In every theme.

## 2026-10-07: too grey, not modern, bland folds

The maintainer, on a My PRs card: "everything is too gray, not modern enough, spoilers are bland", then "you should
be a UX/UI maestro with a dash of modern pazaz". This changes the direction above: less grey, not more. `--faint` and
"quiet controls" stay only for times and labels; the rest gets colour where it means something.

Proposal, not accepted yet: `specs/cardtop-proposal.png` (its page: cardtop-proposal.html; sources in mockups/cardtop/) (right column, Spring Night):
- The card: a faint light from the top, a soft glow of its state colour in its top-left corner, a brighter title.
- The repo name as a coloured dot and word; SHAs in mono blue; "0 fixed" green, "1 new" blue.
- The controls in one lit strip under the title (item "A PR card's controls in one bar on top"); switches that glow
  green when on; Review now a green gradient button.
- Folds ("spoilers") as drawers: a tinted row with a chevron in a circle that turns, the title bright, its count in
  colour, the review's steps as a small segmented bar (done green, skipped hatched); open, a rail on the left and a
  tick per row.
- A finding: a tint of its colour from the left, the code block darker with its few colours.
- The push line: a green dot that pulses softly while the session works.
Still to do before the build: the same in Light, the other pages (All, a repo, Settings, the panel), the maintainer's yes.

## What changes

1. **Weight.** Regular weight by default; semibold only for a card's title, a section's one big number and the
   primary button. Today about 80 rules set 600 to 700 (titles, repo names, status lines, tabs, links, headings).
2. **Controls quiet, content first.** One primary button (Check now). Switches smaller and calm: on is the theme's
   green at low strength with a bright knob, not a solid green block; tabs: the chosen one in a soft fill, not a
   solid green; the log links one quiet row (muted until hover). Colour marks state (running, waiting, failed,
   ready), never decoration.
3. **Three levels of text.** `--text` for what matters (titles, values), `--muted` for detail ("#56 by …", the
   status line's reason), a new `--faint` for the rest (times, paths, labels). Today a card's lines are all near
   `--text`.
4. **No boxes inside boxes.** A card's tags (the repo name, "Stale main", "→ API-4262", "review: auto") become plain
   text: the repo name muted before the title, a state as a coloured dot and word (the "No pills" rule, now kept
   everywhere). A check's pill stays clickable as a link with its dot.
5. **Section names inside the card, small.** "Your turn", "Author's turn", "Review queue", "Repos", "Recent": an
   11 px uppercase label in `--faint` with its count in `--muted`, inside or right above its card group; never a big
   coloured heading. The Your turn colour moves to the cards that need you (their edge), not the heading.
6. **Light.** Every card: a 1 px edge (`--line2`) and a faint light from the top (a white gradient at about 2.5 %
   over the panel colour), over the theme's shadow. The page's background glow stays. The logo or app mark gets a
   soft glow of the brand colour. A progress bar: a gradient of its colour; while it runs, moving stripes and a glow
   of its colour; done, solid. The reviewing card's six-step bar, the workers ring, the queue's spinner, the update
   progress and the menu-bar panel's bars all take it. Icons: a done step's check in a tinted circle, a waiting step
   a dashed ring, a running one a turning ring; a live thing (the chip's dot while checking, a busy session) pulses
   softly. Motion only where something runs now, and none with "reduce motion" on.
7. **Small craft.** Times, counts, durations and SHAs in the mono font with tabular numbers; values in a two-column
   list right-aligned; cards on one grid with one gap (16 px) and one inner padding (18 px 20 px).

## Rules

- Tokens: the new ones (`--faint`, `--line2`, `--sheen`, `--glow-*`) in `ui/tokens.css` for every theme, tuned to the
  gallery's contrast checks; components use tokens only.
- Look first: a mockup of the All tab, a repo's tab, My PRs (one card open), Settings → General and the menu-bar
  panel, in Spring Night and Light, made from the gallery's states with these styles; the maintainer accepts it
  (`specs/restyle-accepted.png`) before the build. A builder that finds no accepted look stops and says so.
- Budgets: the page as served may only shrink; this restyle should take CSS out (fewer one-off rules) rather than add.
  If it must grow, one line in DECISIONS says why.
- DECISIONS gets "PR Watch's look: quiet controls, three levels of text, light on the cards" with the maintainer's
  words. The README and docs pictures are retaken by the release as always; the tour's text does not change.

## Tests

- The gallery in every theme: no text below the contrast floor (`--faint` included), no cut text.
- A guard: no `font-weight` of 600 or more outside the allowed list (card title, big number, primary button,
  section counts).
- A guard: no element with a background and a border-radius inside a `.card` other than buttons and the progress bars
  (no boxes inside boxes).
- With `prefers-reduced-motion: reduce`, no animation runs (the stripes, pulse and spinner stop; the spinner shows
  its static ring).
