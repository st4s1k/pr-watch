# The dev board in Ghostty: block bars and the week as a chart

Replaced (2026-10-29): the board is a window of its own now (specs/devboard.md), which draws the same chart; the rules and
the maintainer's words below for what the chart shows still hold. The terminal parts (block bars, pictures) are gone.

The maintainer, 2026-10-09, after moving to Ghostty: "are there any improvements to the devboard we can make now that
we use ghostty? performance and UI", then "3" (block bars and the week as a chart) "but the question is what will
happen in other terminal apps". Picture: ~/.pr-watch-dev/mockups/specs/board-ghostty.png (source mockups/board-ghostty/board-ghostty.html):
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
- The Usage card's week bar (`thin`, the Bar view's) reads like the 5-hour window's above it: each mark a whole cell
  (█) in its colour, the calendar white, the pause amber, the resume green, so the bar runs on at it with no gap and
  the mark stands over it (the maintainer, 2026-10-14, on the Bar view's bar: "the segment bars are weird thin, but
  with big space"). (The calm one-line week this once covered is gone: a calm week is a folded card, 2026-10-26.)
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
  `state/.progress-series`, as the usage line is, and run only while the pane is open (in any terminal since the Bar
  view's words, 2026-10-14); the dashed pause line ends where
  the week's last 12 h start. Nothing blits the picture: the pane, drawn again, gives the same source while no number
  changed, and the terminal gets nothing new. No text inside the picture: the day names
  are a terminal text row under it, in the board's font; the % stays on the Week line above it.
- Its marks (the maintainer, 2026-10-14; `~/.pr-watch-dev/mockups/specs/usage-lines-accepted.png`, `hooks/weekmarks.ts`): a thin red dashed upright, as the Day view's drop under its ring,
  where the pause line reaches 100 % (the week runs out if builds use all the gate allows; none with the gate off, when
  the last 12 h come first or when it is behind now), and a dotted line from now across to the calendar, then the same thin upright in white,
  a ring where they meet (the calendar catches up if nothing more is used; none when not ahead). Each time ("Fri
  12:50") on a row above the chart, centred on its line, the later one a row up when they would touch. The days start
  at this Mac's midnight, not the reset's hour. Under the gate, each mark's line ("┇ runs out · …" in red, "┋ calendar
  catches up · …"), a blank line before each, then "no pause from …" last.
- No catch-up after the run-out (the maintainer, 2026-10-14, on the Bar view's "runs out Fri 21:10 · catches up Sat
  01:10": "maybe don't show when it catches up if it is after it runs out"): when the week runs out first, the catch-up
  is shown nowhere: no white line, ring, upright or time on the chart, no "┋ calendar catches up" line under the gate,
  no "catches up …" in the Bar view's words. When it comes first, or the week does not run out, all stay as before.
  One place decides it (`weekmarks.ts` marksOf), so every view follows.
- The resume line (the maintainer, 2026-10-14: "the unpause line which will be below the pause line and configurable as
  well", then "5"; `~/.pr-watch-dev/mockups/specs/usage-resume-accepted.png`): a green dashed line parallel to the pause line, gate.json's `gap`
  (5 by default) under it. After a wait, builds go on only once the week fits under it (usage.py writes
  state/gate-held.json, written by the gate's answer; the board reads it): the week bounces between the two lines. Under the
  gate's line, "┇ [on]    5 % ▲▼  resume gap         resume 60 %", its mark green, its own box: the gap under the
  pause points, up to them, and its own switch (the maintainer: "like 5% instead of 35% ... when I move the pause,
  resume moves with it", "I'd rather make it a toggle instead of setting it to 0"; gate.json `"resume": false`, the
  gap kept); off, "┇ [off]   5 % ▲▼  resume gap         builds go on at the pause line" (the layout: "The gate's
  rows" below). The pause box moves both lines, the gap kept. Whether builds wait
  is worked out again at every look (usage.py --gate before a build, and its minute read for the board) from the
  week's own course, the series' 15-minute points: walking them forward, a wait starts where the week is over the
  pause line and ends where it is at or under the resume line, with gate.json as it is now (a pause moved below the use
  waits until the resume line reaches it). Nothing is remembered between looks, so a crossing nobody saw still counts
  (the maintainer, 2026-10-14: "I thought it was supposed to unpause in 8 hours": the line was crossed during a long
  build; then "don't rely on crossing over event, it can be already crossed over"). The switch picks the
  mode ("disable that fit check when resume is on"): on, the two lines alone, no build cost counted (usage.py --gate
  ignores --cost and --running); off, the fit check under the pause line, and only then the Day view's room line:
  "next build fits · about 1.2 % · 35 min · under the pause line", "pause" in amber, its details giving by width. No vertical at the resume line's end: the week never runs down it
  ("it will bounce between resume and pause").
- The zig-zag (the maintainer, 2026-10-14, "A" and "B" of mockups/usage-zigzag and mockups/usage-dayzigzag, then "yes"
  to the median; `hooks/zigzag.ts`; `~/.pr-watch-dev/mockups/specs/usage-zigzag-accepted.png`): from now the week climbs at this week's usual pace (the median of its 15-minute
  steps with use; usage.py --series steps every 15 minutes, "for the day view it's more rough"), waits flat at the
  pause line until the resume line reaches it, climbs again; with no gap it rides the pause line, with the gate off and
  in the last 12 h it climbs straight on. The red line and its time sit where it reaches 100 % ("┇ runs out · at this
  week's usual pace, 1.5 % an hour: builds run about 6 h, then wait about 8 h": one turn, `turnOf`; "held to the pause
  line" with no gap or the switch off); the week chart draws it dotted in the week's tone. Where it rides the pause
  line (no gap, or the switch off) neither chart draws it: the amber line is that part, and the zig-zag over it only
  hid it in the week's tone (the maintainer, 2026-10-14, the switch off: "I don't understand why are we still
  rendering the zig-zag with resume off, it looks like a red line over the pause"; `rides`). Its climbs, its flat
  waits, the red upright and its time stay. The Day
  view draws it in place of the last 3 h's pace, with the resume line in green, both cut to the chart, a ring in the
  week's tone where builds pause and a green one where they go on, their times in the hour row; its line says "At this
  week's usual pace, 1.4 % an hour: builds pause about 05:00, wait about 8 h, go on about Wed 13:20." (a time past the
  day with its day) or, while builds wait now, when they go on (below). The catch-up
  mark is thin and dashed as the uprights, in the text's white (the maintainer: "try making it white first"; its ring, its time and its ┋ too). Worked out again with the series, once a minute while the pane is open.
- While builds wait now (the maintainer, 2026-10-14: "if I move the pause line lower, will there be a thin green line
  from the usage line dot to the resume line? and a time estimate of how long will it take"): the zig-zag starts flat
  (`zigzag().waits`), and where that flat part ends builds go on (`back`: the resume line, or with no gap or the switch
  off the pause line, which it then rides). The week chart draws that part thin, dashed and amber (as the uprights; then
  "it should be red I think, logically, or yellow, communicating pause time"), a green ring where it ends and a thin green upright, its time ("Thu 07:50", to the nearest 10 minutes) in green on the
  rows above the chart with the others (`weekmarks.ts`, mark `back`); the catch-up's white line starts at that ring.
  The Day view draws the same part amber and thin, its ring and hour-row time as before; its line says "Builds wait now,
  till about Thu 07:50 (in about 18 h).", the time green, its day only past the day; narrower, "Builds wait now, till
  about Thu 07:50.", "Builds wait till Thu 07:50.", "Builds wait now.". The gate's words say "builds go on about Thu
  14:20" (was "on pace again about"; usage.py's own words and the reader's parsing stay); with the week's hours read
  the time is the zig-zag's and ", in about 18 h" follows, the time in green in the gate row's words.
- The calendar and gate lines under the card stay as they are, with their marks.

## Builds may use
The maintainer, 2026-10-15: "maybe a dropdown with usage modes, we already have some, let's structure and put them
together somehow beautifully"; to two stacked dropdowns (`mockups/usage-modes`): "I don't understand how to use it";
then "yes" to one sentence, `mockups/usage-onemode` (C). Before it (2026-10-14: "can you make this more structured, so
that the controls don't move when I change value, it's just wrapped text that changes", then "yes build it") the gate
had a row of controls per setting; the gate's switch, mode dropdown, resume row and keep row are now one row.
```
┇ Builds may use all but my work days ▾
                        8 % ▲▼ for each work day left
  Thu, Fri left: 16 % stays yours · builds stop at 84 %
```
- The row (`components/BuildsMay.tsx`): the mark, the grey words "Builds may use", the dropdown. A card too narrow for the
  longest face beside the words (under 40 inside) puts the dropdown on the line under them, from column 2. The mark: red
  for work days and a fixed share (where builds stop, the charts' red line), amber for the calendar, blue for the
  builds' own line (budget, rate, auto, auto (daily)), grey for the whole week.
- The choice's box (`gatebox.tsx`, `bare`: no switch; the number, its unit ("%" unless said), ▲ ▼, three digits' room so nothing moves), then
  a word or two: work days "for each work day left" (0 to 20), a fixed share "kept for your own work" (0 to 100), the
  calendar "ahead at most: pause at 89 %" (0 to 50) and a second box "lower to go on: at 84 %", the 84 green (the gap,
  up to the pause points), then two more, "2 × the calendar's pace at first" (the pause line's start, 0 to 10) and "corner: 0
  sharp, 10 soft" (no unit, 0 to 10); budget "of the week, spread evenly", rate "From" (a toggle "Monday" / "Now", 2026-11-12: "a line from current to the end of the week at a certain angle"; "Now" greys "Start at" out and draws the line from the builds' use when it or the rate was set, a new piece when the rate changes, noted "8 % a day from now, 31 % by Mon 07:00"), "Start at" and "A day" (0 to 100 each; one line for the week, room not used stays); auto five (the maintainer,
  2026-10-20): % "a day at first", % "under the calendar", the corner, "Fri" "builds free from this day" (the day's
  name, 1 to 7) and "17:00" "on, no limit" (the hour, 0 to 23; the maintainer, 2026-10-20: "why is everything is percentages"). The whole week has no box, nor has auto (daily). Under the dropdown's column in a card 60 or more inside (two columns before it, so a one-digit number sits
  right under it), else from column 2; the words wrap in what is left.
- Then one line of what the choice does now, two spaces in, wrapped: work days "Thu, Fri left: 16 % stays yours ·
  builds stop at 84 %" (or "no work day left · builds may use it all"), a fixed share "builds stop at 80 % of the week",
  both with " · they wait now" in red once the week is past it; the calendar "pause 89 % · builds go on about Thu 06:20,
  in about 18 h" (else "on pace"); budget and rate the state and the go-on lines below; the whole week "builds never
  wait"; auto "builds' line 41.2 % now · no limit from Fri 17:00" (from then "no limit until Mon 08:00", " · they wait now" in red
  over the line); auto (daily) "you use about 7.6 % a work day · Thu, Fri left: 15 % stays yours · builds get 5 % until Mon 08:00,
  evenly" (the 15 and 5 bold; with nothing left, "builds wait until Mon 08:00" in red; no pause words, no exemption).
  "no pause from Sun 20:00" stays last where the last 12 h lift the gate (calendar, budget, rate), not for the
  work days and the share, which have no such exception.
- The charts draw the curves (`hooks/curve.ts`, the twin of `usage/curve.py`): the pause and resume lines as paths from 0, the
  builds' line in auto as a curve to where they are free, then 100 %, auto (daily)'s as a piece for each recalculation
  (`state/gate-pieces.json`). Shape: `mockups/usage-buildcurve`.
- The menu: auto first, then auto (daily), then the rest; each row its name and its effect now, the words the maintainer's ("keeps your
  7.6 % a work day, the rest evenly", "they never wait", "8 % a work day: stop at
  84 % now", "20 % kept: stop at 80 % now", "40 % ahead at most: pause at 89 %", "40 % of the week, spread evenly",
  "starts at 0 %, then 5 % a day"). A pick writes `"mode"`; every number stays, so a switch back finds them.
- The rate (the maintainer, 2026-10-19: "controlling the rate of change for the usage build line would be nice ... as a
  separate control in dropdown", then "yes, speed limit, fold it in"): a speed limit, not a budget in other units. The
  builds' line starts each day at their use at the day's start (the reset's hour) and climbs at the rate; a quiet day
  is not carried over; builds wait above it. The state: "builds used 3 % today · their line now: 4 % · 1 % under it".
  usage.py's words: "builds 3.1 % of their 4.0 % today (from 2.0 % at 08:00)". On the charts the line is today's, drawn to
  the day's end; the forecast goes on at its slope, so past today the picture is an upper bound.
- Under the row everything else keeps its place: the calendar above, the rows of the builds' own line (below), the legend
  rows and "no pause from …" under.
- The box's number is an edit field (the maintainer, 2026-10-15: "all controls that have arrows for
  incrementing/decrementing numbers should be editable <editable number only> % ^v"): a click on it, or a digit,
  starts an edit, the field blue and underlined with a block where the next digit goes; digits only, three at most,
  Backspace takes one back; Enter, Tab or the pointer leaving the box keeps it (within the box's range), Escape drops
  it (where the terminal hands Escape to the box: Claude Code keeps it to give the focus back); ▲ ▼ step from the
  typed number. Each press shows at once and is written to gate.json after a run of presses.
- The charts follow a run of presses GATE_MS (0.3 s) after its last press, not once gate.json is written (the
  maintainer, 2026-10-15: "it takes a couple of seconds to update the chart when changing budget value").

## The builds' own budget
The maintainer, 2026-10-14: "will builds still happen the whole week alongside with my own use?" The pause line caps
only the week's total: the runners used about 30 % of the week in their first 16 h, then stopped for days. Chosen:
"A" of `mockups/usage-builds-budget` (the chart draws the builds' own use and their even line), with a 40 % budget.
- The choice: gate.json `"mode": "budget"` and `"budget": 40` (whole % of the week), "their own budget" in the "Builds may
  use" dropdown (no pill row; above). A switch to it starts at the budget kept, 40 % at first; every other number
  stays. An older gate.json with a budget and no mode is this choice.
- The builds' own use: the runners' sessions, by the ids the runners write in `sessions/*.txt.sid` (every session
  `board-window/src/session/mod.rs` starts: the three runners' builds, fixes and rebases, the doctors, the errors triage, the
  groom), their agents' logs too; one rule in `usage/builds.py` and `hooks/reader/shares.ts`. Measured that day: the
  folders alone found 6 % (the queue and bug runners run in the clone, beside the maintainer's own sessions), the ids
  36 %. PR Watch's sessions: project folders with "pr-watch-checkouts". `usage.py --series` gives the builds' course
  ("builds", at the same x as "points") and PR Watch's use ("prwatch"); the plain run says "builds 36.6 % of their 40
  %" in its pace words.
- The gate (`usage/budget.py`): the budget line runs from 0 where the pace line starts (the week's start)
  to the budget at the reset. A build waits while the builds' own use, what the running builds still spend and its
  cost (--running, --cost) are over the line now, or the week's total plus those would pass 100 %. The week's last
  12 h hold nothing. The maintainer's own sessions and PR Watch's never wait. Whether builds wait is worked out again
  at each look from the builds' own course (state/gate-held.json tells the board). The wait's words and "on pace
  again about" say when the line reaches the builds.
- The card (`components/Budget.tsx` the words, `BuildsMay.tsx` the rows), as the mockup, the gate in three rows (the
  maintainer, 2026-10-14, on "┇ builds 37 % of their 40 % · by now they may use 13 % · Builds' budget ▾ [on] 40 % ▲▼"
  over "builds go on about Sun 19:40, in about 101 h": "this is a bit confusing", then "yes and fold in"): the
  setting, the state, the time.
  - "┇ Builds may use their own budget ▾" over its box "40 % ▲▼ of the week, spread evenly" (the mark blue as their
    line, the box 0 to 100), then the grey state and time in the text column (below).
  - Under them in the text column, "builds used 37 % · their share by now: 13 % · 24 % over it": grey words, the
    numbers bold (the share blue); "24 % over it" red when over, "13 % under it" green when under ("just over it" when
    both show the same %), never broken over two lines. Off, "builds used 37 %" alone.
  - While they wait, under it "builds go on about Sun 20:00, in about 101 h, when their share reaches 38 %", the time
    green; when only the week's last 12 h let them, ", when the week's last 12 h start". Under their line, none.
  - Each wraps, two spaces in; nothing drops by width any more ("Builds may use" above).
  Then "your sessions 23 % · PR Watch 8 % · together 14 % a day · the gate never stops these" (the maintainer, on "you
  23 % · … · never held": "I also don't understand this"), the numbers bold, "the gate never stops these" dropping
  first, then "together …"; "┇ runs out about Fri 18:40 · at this week's pace" in red, "no pause from …" (the calendar
  line is above the row now). No resume row in this choice.
- One go-on time everywhere (the Day view's "next build waits till Sun 20:00" and the card's "go on about Sun 19:40"
  disagreed): the card's third row, the week chart's green ring and its time, and the Day view all say when the next
  build fits, as `dayroom.ts` and usage.py's gate say it (its own cost counted, to the minute; nothing holds in the
  week's last 12 h, so at the latest where they start). With no next build known, where their line reaches their
  use, as before.
- The week chart (`hooks/budget.ts`, `weekchart.ts`): the total as before; the builds' own use as a blue line with its
  dot, their budget line blue and dashed; the week from now dotted in its tone (you and PR Watch at this week's pace,
  the builds flat while they wait, then along their line) to the red upright where it runs out; while builds wait,
  the amber dotted wait from their dot to a green ring and upright where they go on (the next build's time), its
  time in green on top. No pause, resume, catch-up or zig-zag lines.
- The Bar view says nothing twice: the gate's rows under it say the builds' share and when they go on, so it says
  only "runs out Fri 18:40", and with no run-out no row (and no blank row before it). The Day view draws the week's
  forecast; its room line says "under the builds' line". The queues' "builds pause here · go on ≈ …" lines go by the builds' line (`forecast.ts`).

## The Day view on any day
The maintainer, 2026-10-21: "I want to be able to hover on a day of the week, and zoom in on day view for that day"; to
the mockup (`mockups/usage-modes`, panels 6, 7, 11): "all looks good".
- On the week chart the pointer on a day lights its column (the day from 08:00, the reset's hour, to 08:00) and a box
  of 3 lines opens under the days' names: "Tue 13 Oct  18.6 % · 3.8 % over the 14.8 % allowed" ("under" in green), who used
  how much that day, "click: zoom in on Tue". A click opens the Day view on it (`hooks/dayhit.tsx`, `input.ts`; the pick
  kept in `$.state` "day"). A day after now is not offered. Day picked from the dropdown still opens today.
- The Day view's line: "‹ Mon  Tue 13 Oct, 08:00 to 08:00  Wed ›  back to the week" (`components/DayWho.tsx`); no ‹ on the
  week's first day, no › on today. The Week line says "Day ▾  18.6 % · 3.8 % over the 14.8 % allowed".
- The chart counts that day's own use from 0 at its first hour, for every day, today included (`hooks/dayscale.ts`): its top
  is the day's use, or on today the zig-zag, its meeting with the pause line, the room's top or its ring when higher.
  The area is three bands, bottom to top builds, PR Watch, your sessions (`hooks/daybands.ts`; blue, green, orange), a thin
  line of the card's colour on each top; the line the week allowed that day and the calendar lie on a ring of that colour.
  Without PR Watch's course (an older usage.ts) one plain area. A past day has no zig-zag, room or pace lines.
- Under the chart a strip of the day's 24 hours stacked in the same colours, the hours row, the legend "▌ builds 4.4 %
  ▌ PR Watch 7.2 %  ▌ your sessions 7.0 %  that day", and that day's table: that day and an hour at most for builds, your
  sessions, PR Watch and all; "the week allowed 14.8 % that day: 89.0 % left over 6 days"; in budget mode the builds
  against their line.

## The share you keep
The maintainer, 2026-10-15: "keep an eye on the usage, I want at least 20% left for my own use". Since "Builds may use" two
choices of the dropdown (before it a row of its own, in every mode, with a switch):
- "all but my work days": `"mode": "workdays"`, `"keep_day": 8`: the share kept is 8 % for each work day left (Mon-Fri:
  today, when a work day, and each work day after it whose date is before the reset's date, so Thu with a Monday reset is
  Thu and Fri, 16 %; Sat and Sun keep 0), at most 100. "all but a fixed share": `"mode": "share"`, `"keep": 20`. A
  build waits while the week used, the builds running and its own cost are over 100 % less it; whatever else is set,
  today's override and the week's last 12 h too. Its words: "Build waits for room: 79 % of the week is used; 20 % is kept
  for your own work."
- The now-line says where builds stop, "Thu, Fri left: 16 % stays yours · builds stop at 84 %" or "builds stop at 80 % of the
  week"; past the line " · they wait now" in red. The mark is red.
- Both charts draw the line at 100 % less the share kept as a thin red dashed line across: the whole week on the week's
  chart, the day on the Day view when it is within the day's height. None in the other choices.

## The day as a chart (Ghostty)
The maintainer, 2026-10-12, on the week chart: "can this chart have another view for the week - day, this way I could
estimate visually when my usage runs out and the segments would be more granular with hours"; then "yes queue it" to
`usage-day-accepted.png`.
- The card's "Week" becomes a dropdown, "Week ▾": Week, Day (`ui/Dropdown.tsx`), the pick kept across reloads in
  $.state (`hooks/listsio.ts`). Only where the week is a chart; elsewhere the card stays as it is.
- Bar, its third pick (the maintainer, 2026-10-14: "I want to be able to switch between ghostty and regular view, if it
  is possible to display some of the new info we added to the usage on the linear view would be nice", then "yes"):
  the one-row bar, and under it, as under the bar in every other terminal, the chart's news in words: "runs out Fri
  20:30 · catches up Fri 13:30 · builds run about 6 h, wait about 8 h", the run-out time red, the catch-up's white
  (none after the run-out, above), the rest giving by width (`WeekChart.tsx` barWords); none without the week's hours. While builds wait, the line under
  the gate says when they go on, and a row over the words too (below). A first try (dev/parked/bar-view.patch) showed "about NaN h" and put the gate's boxes
  a row too high: a helper named `h` hid JSX's own `h`, so the row was a bare string, which the box placing does not
  count. No .tsx file names anything `h` (`tests/test_jsxname.py`); the boxes are tested on their lines in every view.
- While builds wait now, the Bar view (and the bar in every other terminal) says when they go on, in a row of its own
  right under the bar, over the words row (the maintainer, 2026-10-14: "a bit unclear how this bar is supposed to
  achieve resume ... is it when calendar reaches green? cause that bar only grows", then "yes build C" to
  `mockups/bar-goon/bar-goon.png`): "builds wait · go on about 20:30, in about 8 h, when the green tick passes 66 %".
  "builds wait" red, the time green and bold, the rest grey; the time has its day only when not today's ("Thu 07:50");
  66 % is the week used as the card shows it. The tick is the one the bar draws where builds go on: with the resume
  line off (or no gap) "the amber tick", at 0 points the calendar's "white tick". By width the tick's part gives
  first, then ", in about 8 h". Builds wait now while a wait holds (`gate_held`) or the zig-zag starts flat
  (`waits`). The time is the zig-zag's go-on (`back`); without it (the week's hours not read), usage.py's time alone,
  with no hours; with neither, "builds wait · go on when the green tick passes 66 %". No
  row when builds do not wait, with the gate off or in the week's last 12 h (`WeekChart.tsx` barWait). The words row
  under it stays as it was.
- Day draws the week's day that holds now, from the reset's hour to the same hour next day (08:00 to 08:00 for a reset
  at 07:59): a faint line at every hour, a stronger one every 3 h, the hours under it every 3 h ("08 11 14 …"). Its
  height runs from the day's first value (down to 10 %) to the pause line at the day's end (up to 10 %; 100 % where
  there is none). Lines that leave that height are cut where they leave it, their slope kept. The week's lines in
  it: used so far with its area and the dot at now, the calendar, the pause line.
- The last 3 h's pace (from the series' hourly points) is a dotted line from now up to where it meets the pause line,
  or 100 % where there is none (the gate off, the week's last 12 h, a pause point past 100 % on the week's last
  days), a ring there with a dotted drop under it, and that time, to the nearest 10 minutes (as the gate's go-on
  time), centred under the ring in the hours row in the week's tone, in place of the hours it covers. The pace and
  that point start from the week with its tenths (the series' last point: usage.py adds what this Mac used since the
  live whole % last went up; the maintainer, 2026-10-13: "can the extrapolated pause line time be more accurate?").
  Under the chart one line, the longest way that fits: "At the last 3 h's pace, builds pause at about 20:40.";
  against 100 %, "… the week runs out at about …"; not within the day, "… builds do not pause before 08:00." (the
  gate off: "… the week does not run out before 08:00."); past the line already, "Builds wait now: the week is past
  the pause line." (at 100 %: "The week has run out.")
- The numbers are `hooks/dayview.ts`, the picture `hooks/daychart.ts`, the rows `components/DayChart.tsx`; the hours
  count from the week's start, which `usage.py --series` now gives ("start"). A series kept from before it shows the
  week until the next read.

## Tests
The terminal check (ghostty, others), the bar glyphs per terminal, the half-cell end, the series from a fixed cache,
the chart's pixels at a few points (the calendar line's ends, the dot), one row and no Image outside Ghostty, the
picture drawn again only when the numbers change. The day (`tests/dayview.test.ts`): its window across the reset hour,
the height's range, the crossing time from fixed points (past the pause line's end too, and 37.4 %
against 37.0 %), the line's wordings, the hours row, a line cut to the height, the pick kept. Not checked here: that
the dropdown's open list shows over the chart in Ghostty (a real window); the maintainer sees it at the first pick.
The gate's rows (`tests/gaterows.test.ts`, `tests/gatebox.test.ts`, `tests/weekmarks.test.ts`): the controls at the
same columns for 5, 25, 50, 79 and 100, on and off, in both modes and at three widths; the words wrapped, colours
kept; each box on its line with the words wrapped to 3 lines; the number typed, kept on Enter, dropped on Escape, the
box's width the same throughout; the chart following GATE_MS after the last press while the write still runs.
