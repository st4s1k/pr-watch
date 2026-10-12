# The dev board in Ghostty: block bars and the week as a chart

The maintainer, 2026-10-09, after moving to Ghostty: "are there any improvements to the devboard we can make now that
we use ghostty? performance and UI", then "3" (block bars and the week as a chart) "but the question is what will
happen in other terminal apps". Picture: specs/board-ghostty.png (source mockups/board-ghostty/board-ghostty.html):
left today, middle block bars, right block bars and the chart. Build the right one.

## Which terminal
- The board asks once per session which terminal it draws in: `$.env.get('TERM_PROGRAM') === 'ghostty'` (one place,
  a list, so kitty can join later once tried). Tested by the maintainer on 2026-10-09: Ghostty draws block glyphs
  itself, with no seam; IntelliJ's terminal and Terminal.app show seams between cells and rows (the reason for
  paint.ts's box-drawing bars since 0.6.4 and 0.6.5).
- Everywhere else nothing changes: today's lines and today's week bar. Never the Image's `alt` in a 6-row box: a
  terminal that is not on the list gets the one-row bar, not a blank box with dim words.
- Each Claude session reads its own terminal, so the same board can show both looks at once.

## Block bars (Ghostty)
- Every Raster bar: the In flight journey, the week, the 5-hour window, the tests job's bar. A bar is a row of lower
  half blocks (▄) on the track colour; the fill ends at half a cell (▖), not the mockup's 1/8 (no glyph does 1/8 at
  half height). The marks (the calendar) are a thin full-height line (▏) in the text colour, the gate's in amber.
  The journey (the tests job's bar too) has no mark: its fill ends at now (2026-10-12, the maintainer, on a now
  cell's thin line with empty space each side: "what is the now gap?").
- Motion stays as it is (paint.ts / motion.ts: the light along a running stage, 8 frames a second): only the glyphs
  change.

## The week as a chart (Ghostty)
- The Usage card's week bar becomes a picture, 6 rows by the card's width (the API's `Image`, keyed so `$.ui.blit`
  swaps it): Monday to Monday from the week's reset; what is used so far as an amber line and area (green when on
  pace, red when builds wait: weekTone), the calendar as a grey diagonal, where builds pause (calendar + the gate's
  points) as an amber dashed line, the gate off: no pause line; a dot at now.
- The data: usage/usage.py gets `--series`: the week's use per hour since the reset, from the replies it already keeps
  (usage-cache.json: each reply's time and size), in % of the week as the board shows it. The board reads it with
  its 5-s read but draws the picture again only when a number changed.
- The pixels are the board's own: RGBA (`{ rgba, width, height }`, at 2x the cells for a sharp line), drawn by a small
  pure function (lines, a dashed line, an area, a dot), tested on its pixels. Built (2026-10-12): a cell is 16 by 32
  pixels (`hooks/weekchart.ts`, on `hooks/pixels.ts`); `usage.py --series` is kept a minute in
  `state/.progress-series`, as the usage line is, and run only while the pane is open; the dashed pause line ends where
  the week's last 12 h start. Nothing blits the picture: the pane, drawn again, gives the same source while no number
  changed, and the terminal gets nothing new. No text inside the picture: the day names
  are a terminal text row under it, in the board's font; the % stays on the Week line above it.
- The calendar and gate lines under the card stay as they are, with their marks.

## Tests
The terminal check (ghostty, others), the bar glyphs per terminal, the half-cell end, the series from a fixed cache,
the chart's pixels at a few points (the calendar line's ends, the dot), one row and no Image outside Ghostty, the
picture drawn again only when the numbers change.
