# One look across the app: rows on one surface

The maintainer (2026-10-08): "my PRs header should be a whole app style consistency redesign"; on a trial that only
tweaked today's page, "I don't like what I saw" (barely changed; the panels and cards; the headings); then, of two
mockups, "I'd go with A".

## The accepted picture

`~/Workspace/pr-watch-tools/mockups/redesign-rows/redesign-rows.png`, built from `body.html` and `extra.css` in the
same folder. Its CSS is the source of every value: copy it, and map it onto the theme tokens only where a token has
the same value (the build compares a screenshot with this picture before it commits; tools item "A build that
changes the look matches its accepted mockup").

## What changes, everywhere

1. **Sections are one surface each.** "Your turn", "Reviewing now", "Author's turn", Review queue, Repos, Recent: the
   heading sits inside its surface, sentence case, the count in a muted weight. No more small grey capitals.
2. **PRs are rows, not cards.** Three columns: the title with its repo, number and author under it; a state mark with
   the state words; the time. Rows are split by a faint line. No coloured left bars.
3. **State marks:** amber dot = needs you, blue dot = reviewing, red diamond = the author must fix, hollow ring =
   waiting. The words beside the mark carry the colour.
4. **Reviewing now** is the one bold part: the current step written large ("Looking for problems in 12 files") over
   one segmented bar for the five steps, the Review step split into its sub-steps, the current one lit blue; a faint
   blue wash on that section only.
5. **Switches** are the slim ones (28 x 16, the green gradient and soft glow when on), every switch in the app.
6. **Tabs** are plain words with an underline under the chosen one; the count after the name.
7. **The header** is one row: title, the check status, Check now, the interval, then the version, the coffee, the
   icons and power.
8. **Review queue** workers use a − 1 + stepper; **Repos** carries Auto review on its heading; **Recent** pages with
   ‹ 1 2 ›.
9. **My PRs** gets the same rows and its header from the picture's second frame (title, summary, Auto-rebase, the
   four steps in one row; one step per row where they do not fit).
10. **Settings, dialogs and the other panels** (Logs, Activity, Sessions, Errors, What's new, the tour) take the same
   surfaces, headings, switches and spacing.
11. **No dark strip for a card's actions.** Review now, its level ("comments only"), Approve, ··· and the rest are
   plain blue links on the row's own surface, as in the card-structure picture's last line; no darker rounded box or
   well around them, on any band (Your turn, Author's turn, Quiet, My PRs). The maintainer (2026-10-08), on Your
   turn's cards: "hope this stupid dark card/line will go away with future UI improvements in the queue".

## Fonts: Ubuntu Sans titles, Noto Sans text

The maintainer (2026-10-08), after comparing fonts on look A (`mockups/fontpairs/`: sheets `sheet` to `sheet4`, and
`notointer` for Inter against Noto): "go with Ubuntu Sans" for titles, then "noto it is" for small text and text
blocks. Titles (the app name, section headings, the big step line, dialog titles) use Ubuntu Sans; everything else
(rows, meta, buttons, tabs, settings, release notes, findings) uses Noto Sans. Both are variable fonts, weights 400
to 700, one file per script. The app works offline, so it ships them from `specs/fonts/` into `dashboard/fonts/`:
`ubuntu-sans-latin-variable.woff2` (31 KB) and `ubuntu-sans-cyrillic-variable.woff2` (22 KB) with `LICENCE.txt`
(Ubuntu Font Licence 1.0); `noto-sans-latin-variable.woff2` (36 KB) and `noto-sans-cyrillic-variable.woff2` (20 KB)
with `OFL.txt` (SIL Open Font License 1.1). Cyrillic is shipped because teammates' comments and names come in Russian.
Keep each licence beside its files; never rename or modify a font. One `@font-face` per file with its
`unicode-range` (from Google Fonts' CSS) and `font-weight: 400 700`. Stacks: `"Ubuntu Sans", -apple-system,
system-ui, sans-serif` and `"Noto Sans", -apple-system, system-ui, sans-serif`, so a missing file falls back to
today's font. Numbers stay tabular where they line up. Check against `mockups/fontpairs/b6-noto/b6-noto.png`. The
menu-bar panel keeps the system font (it is native and frozen).

## Flat, not 3D

The maintainer, the same day, on mockup B (lifted cards, light and shadow): "3d is too oldschool". Surfaces are
flat: no drop shadows, no lifted cards, no top lights, no bevels, no gradients on surfaces. The only glows are the
slim switch's (accepted) and the current step of Reviewing now, both as in the picture.

## Taken over from "PR Watch takes the dev board's look"

That item (queued earlier, confirmed with "it's more than that") is replaced by this one. Kept, because they fit A:
regular weight by default (bold only for a title, a big number and the primary button); one primary button; colour
only for state; text in three levels; a PR's tags as plain text with a coloured mark, never boxes inside boxes;
numbers tabular and aligned; nothing moves with reduce motion. Dropped as 3D: the faint top light on every card, the
progress bars' moving stripes and glow, icons as tinted rings.

## Tokens and themes

Only the nine theme tokens (bg, panel, line, text, muted, green, blue, amber, red) differ per theme; every other
shade is a `color-mix()` of them, as in the picture's extra.css, so every theme gets the look. The switch is drawn
from the theme's tokens too (on: a gradient from the theme's green lightened to its green, with a soft glow of it; off:
muted mixed into the panel), so a light theme gets a light off-track. The maintainer, 2026-10-08: "there are also
other themes"; the look in Light, Ocean Breeze, Spring, Dark, Cosmic and Steampunk:
`~/Workspace/pr-watch-tools/mockups/applook-themes/sheet/sheet.png` (one folder per theme beside it). Steampunk's
"blue" is its brass, so its review step glows brass. The GitHub themes, when built, take the look the same way.
Every theme is shot and checked for contrast (`shoot.py --scan`).

## Unchanged

The words, the features, the places of controls (except where the picture moves them: Auto review onto the Repos
heading, the status into the header row), keyboard use and focus rings. The menu-bar panel stays as accepted on
2026-10-01 unless the maintainer says otherwise. No pill or chip rows.

## Order and pictures

The runner may cut it into commits, each shippable: the tokens, switches and headings; the main page's rows and
Reviewing now; My PRs; Settings and dialogs; the other panels. The tour, the docs pictures and the README pictures are
retaken with the last one.
