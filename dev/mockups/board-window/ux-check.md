# The board window's layout, round 3: modern, calm, one component per job

Open it: `$HOME/.cargo/bin/cargo run --example show` in `dev/board-window/`. Pictures here, at 144 dpi unless named:
the board as it opens (`board.png`, its top 4,088 pt: a texture holds 8,192 px; `look-top.png`, its first 1,250 pt),
the whole board at 72 dpi (`look-whole.png`), 640 wide (`look-narrow.png`), the two columns (`two-columns.png`), the
board capped on a 1,700 pt window with Notifications and Errors open (`wide-capped.png`), a runner's icons with a
greyed Session's reason (`runner-icons.png`), Settings open (`settings-open.png`), a row open in place (`row-open.png`),
Usage's week in auto (daily) (`usage-week.png`), a day hovered on the week chart (`week-day-hover.png`), the Day view
of today and of Tuesday (`day-today.png`, `day-tue.png`), and round 3's others (a cut line and a chart point hovered, a
card folded, a queue sorted, a row hovered, the Tools lane open). Every state is made by pressing the real widgets
(tests/board.rs, tests/top.rs, tests/usage.rs, tests/look.rs). Measured in the window at 1100 × 900 pt (the example's
size), 640 wide and 1,700 wide, from the read of 2026-10-29 05:58.

Round 3 (the maintainer, 2026-10-29: "make it as good looking and modern as possible, and use existing components for
consistency and a natural feel"). On the first live window: "it looks amazing", "so snappy and quick". Built since,
from the maintainer on that window: a row opens in place; Usage's Day view; the gate drawn as auto (daily) draws it;
the top in two columns, Notifications and Errors full width under them, the board stopping at 1,400 pt.

The chart's lines are the terminal board's own numbers: its model (keepsteps.ts, budget.ts, dayroom.ts, dayview.ts)
ran once on the saved read (`fixtures/chart.mjs`, `fixtures/chart.json`). So the window and the terminal board draw
the same staircase, builds' line, run-out and days.

## One component per job

| Job | Component | Where |
|---|---|---|
| Act | egui's button: icon and words, 24 pt tall | Runners' Pause, Stop; In flight's Pause, Session, Watch; Tests' Log, Pause; Sessions' Log, Clean up; Notifications' and each Done's Mark all seen; Errors' Clear done |
| Act on one row | the same button, framed only under the pointer | Park, VIP and Pause here on the queue row under the pointer; Remove pause on the amber pause line; Clear on a finished error; Unpark on a parked row |
| Act by icon | 24 × 24 pt, the icon set's icon, its name on hover; greyed with its reason when it cannot act | each runner's Pause and Session (Session greyed while nothing builds); Previous page, Next page under a long table; Dismiss on each notification |
| Step to the next | a frameless button, the chevron on the side it goes and the day's name | the Day view's day before and after |
| Pick one of several | egui's ComboBox, the icon set's chevron; a face never wraps | Week or Day; Settings' models, efforts and source; Rows (4, 6, 8, 10, all); Builds may use |
| A number | egui's DragValue and two 22 pt step buttons (the chevron up and down); a click types, Enter keeps, Escape drops | Builds may use's boxes |
| On or off | egui demo's toggle switch | Settings: workflows per runner, API credit, Cloud |
| Go elsewhere | egui's link | Billing, Usage, "N other Claude sessions on this Mac", Back to the week; in an open row: a release's page or commit page, a spec, an error's record; In flight's commit |
| A list with columns | egui_extras' TableBuilder: names sort, the row under the pointer lit, a click opens it in place | Runners, Settings, Errors, Released, each lane's Queue, Done and Parked |
| Fold | egui's CollapsingState, the icon set's chevron turning | every section, lane and part; a click anywhere on the header |
| A state or a size | a tinted pill | a lane's state, a size, Sonar's word, an error's level and state, VIP, Building, the week's pace |
| Say what holds the builds | a tinted callout: icon, title, detail | "Builds wait for room" |
| A big number | its name over it, a line under it | Usage's four figures |
| The week, a day | egui_plot, values on hover; a day's hours by who as egui_plot bars in the same plot, so the hours line up | Usage's Week and Day |
| How far | egui's progress bar, 4 pt | a build's stages; each runner's share, with no track (it compares runners, it is no scale to 100 %) |
| Something runs | egui's spinner | a building lane's pill, a running stage, the queue's building row |

Painted by hand, as no component fits: the fold chevron (the icon set's image, turned), the switch (egui's demo), a
legend's mark with its words (one piece, so a wrapping row never parts them), the status dots.

## Verdict (ux-check)

| Task (how often) | Where it is noticed | Path: clicks · place · leaves screen · remember | Law | Verdict |
|---|---|---|---|---|
| See whether the builds run, and why not (many times a day) | Runners' State column; the callout "Builds wait for room: Room about 07:30, looks again 06:20" | 0 clicks · Runners 71 to 491 pt, the callout under it, both in the first screen · nothing · nothing | Visibility of system status | Best. Weaker: the same amber "Waits for room" on 4 of 5 runners and 2 lanes; a planned wait looks as loud as a fault |
| Check the week against the calendar (several a day) | Usage's four figures and the chart | 0 clicks · Usage 71 to 675 pt beside Runners: figures and the whole chart in the first screen (before: 663 to 1,132, the chart's lower half under it) · nothing · nothing | Von Restorff | Best. Weaker: the chart is 492 pt wide at 1100 (964 in one column); it grows with the window to 808 pt at 1,416 wide and stops there (before the cap: 1,092 at 1,700) |
| See who used a day (daily) | a day of the week chart | the pointer on the day, 0 clicks · the day lit, a tooltip at the pointer: its use against what it was allowed, builds, your sessions, PR Watch, then the hour · the tooltip covers part of the chart · nothing | Recognition over recall | Fine. Weaker: hover only; on a phone it is the Day view's table |
| Open a day (daily) | the day on the week chart, or "Week" over the chart | 1 click on the day, or 2 (Week, then Day: today) · the Day view replaces the week in the same card · the week chart · which day: the title says it, "Wed 28 Oct, 07:00 to 07:00" | Fitts | Fine: the day's column is 89 pt wide. Weaker: Back to the week is 369 pt right of the day before, 4.6 bits |
| Pause one runner (daily) | its State | 1 click · Pause 24 × 24 pt at the row's start, 219 pt from the state, 3.3 bits (before: 77 × 24, 260 pt, 3.6 bits) · nothing · nothing | Fitts | Fine. Weaker: an icon only, its name on hover; "Pause" pauses all on Runners' header and one on a row |
| Read a row's whole text (several a day) | a title cut with … | 1 click anywhere on the row · it opens in place, the rows under it move down by what it takes (58 pt for a two-line title) · nothing · nothing | Proximity | Best: no window over the rows. Weaker: one row at a time; the text is the read's, not yet the item's own |
| See what a lane builds next (several a day) | a lane's header and its Queue | 1 scroll · Features at 1,291 pt, 1.43 screens down (before the two columns: 1,672, 1.9) · the top cards scroll away · nothing | Serial position | Fine. Weaker: every lane is still under the first screen |
| Park or VIP an item (a few a day) | the queue row | the pointer on the row, then 1 click · Park 67 × 24 pt at 744 pt from the title, 5.0 bits; VIP 60 × 24 at 815 pt, 5.1 bits · nothing · which row | Signifiers | Weaker: no sign at rest; the farthest targets on the board, at the row's right end |

What would change it: a narrower window (under 1,000 pt) puts Usage under Stuck, before Notifications and Errors, as at
640; Usage at 587 to 1,191 then, the lanes at 1,807. A wider one (from 1,416 pt) keeps the cards at 1,360 pt in the
middle, equal margins on both sides (170 pt each at 1,700); Usage is then the shorter column (71 to 540 against the left
column's 577), and Notifications starts under the left column at 587. At 1100 it is the other way: the left column ends
98 pt above Usage (577 against 675), an empty strip under Stuck, and Notifications starts at 685.

States: today's read checked; a past day (Tuesday), today and the week checked; a greyed Session's reason checked;
Settings open in the 456 pt column checked (it fits: each model over its effort); a window wider than the cap (1,700)
checked, the header bar still full width. Empty checked for a lane (the Rust lane) and for a Day view with no days
("The day's hours are not read yet."). Long titles checked (whole when the row opens). A day where the week runs out,
or where builds stop within its height: not in this read, not checked. A room that fits: not in this read, not
checked. Loading, a failed read and a stale read: not checked (no live read yet).

First look (someone who never saw it): "room", "doctors", "groom" are words only the maintainer knows. Fine for a tool
only the maintainer uses.

## Words

- The builds' return, now four times on one screen: the callout's "Room about 07:30", the queues' "go on about
  07:30" and "07:26", Usage's words "Builds go on about Thu 07:00", and the chart's green ring at Thu 07:31 (the
  terminal board's model: where the next build's room comes). The first two and the ring are the next build's room,
  the words are the gate's. For the maintainer: one time, said once?
- "Live 05:58 every 5 s": the header says Live whatever the read's age. The window's build says when a read failed
  or is old.
- An open row ends "The item's text shows here in the real window.": the read has no item's text yet; the window's
  build reads dev/queue/items/<id>.md there, formatted.

## Look (frontend-design), what changed today

- The Day view's legend names the bands only; that day's table under the chart gives how much (each thing once).
- A legend's mark and its words are one piece: a wrapping row had parted "Builds stop" from its dashes, and a row of
  nested rows did not wrap at all (it widened the card).
- A dropdown's face never wraps ("Sonnet 5.5" broke in two in Settings' narrow column).
- Kept: one graphite theme; colour only for state; the system's own font; sentence-case titles; Usage the one loud
  card, now beside Runners; every list a table. The Day view's bands keep the terminal board's colours (builds blue,
  PR Watch cyan, your sessions orange), the hours' strip the same.

## Done, from the maintainer on the live window

- A click on a row opens it in place, one row open at a time; a second click folds it (quiz "Expand in place"). It
  keeps its first line; its text runs under it, from the Title column to the table's right edge. A cut title shows
  whole there. Row actions have a slot of their own at the end of the line, so the line never moves on hover.
- Usage's Day view, as the terminal board's: "Week" or "Day" over the chart; the day hour by hour from the reset's
  hour; its three bands by who and each hour's strip; the step to the day before and after, and back to the week;
  the next build's room; that day's table. A day on the week chart shows who used it, and a click opens it.
- The gate as auto (daily) draws it: where builds stop as a staircase, the builds' line in its daily pieces, the week
  from now to where it runs out, the wait to where builds go on; the dropdown reads "auto (daily)".
- The top in two columns, Runners with the builds' callout and Stuck on the left, Usage on the right taking the rest;
  Notifications, Errors and every card after them full width under both; one column under 1,000 pt, in the same
  order; the board stops growing at 1,400 pt, in the middle of a wider window; each runner's Pause and Session as
  icons at its row's start (quiz "Two columns", then "maybe adaptive?", then "Rest below, width cap").

## Questions

1. Lanes above Usage? Answered 13:55: they stay below. Drawn so.
2. Park and VIP only on hover? Answered 13:55: yes. Drawn so.
3. The builds' return said once, one time? Drawn as the read and the model say it, four times.
4. The chart's numbers: the window takes them from the terminal board's model, kept in TypeScript and given in the
   read (least code, the same lines as today), rather than written again in Rust? Drawn so.

Good to build the window from this?
