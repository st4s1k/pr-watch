---
name: the-dev-board-is-a-window-of-its-own-drawn-with
date: 2026-10-29
section: how-we-build
state: in force
---

# The dev board is a window of its own, drawn with egui, not a Claude Code plugin (2026-10-29).

A small Rust app
under `dev/` (never shipped) shows the board in a native window, on any of the three systems. It reads the dev
side's own data through `progress.mjs --json` (the read stays TypeScript) and PR Watch's through its public
interface. Its buttons run `run-queue.sh` commands. Its charts are egui_plot's, so no picture is left behind in a
terminal. `/progress` becomes a skill that runs a command and prints its text. This session's name, `pr-watch-dev`,
comes from the smallest thing that can set it. The Claude Code plugin (dev/devboard's panes and its terminal
pictures) goes. The window's layout is drawn and shown before its panes are built. The board's terminal-layout rules
(about 80 columns, box-drawn lanes) give way to the window's own layout.

Why: the maintainer, 2026-10-29: "how about, making a tauri app for dev tools? seems like claude plugin doesn't give
much except a side panel interface for an app that could be external?", "you can even use some fancy rust UI library
that is high performance like egui", "progress can be a skill/command, that calls a binary returning the progress
data", then "go, record both and queue the board". The terminal cost the board charts drawn as pictures Claude Code
places and deletes itself (the leftover chart lines). It also cost CPU and memory inside the Claude session's own
process (17 to 90 % and about 1 GB with the board open). It also cost an 80-column layout.

The plugin keeps only `/devboard`. It names this session `pr-watch-dev` and opens the window, with no Claude turn.
Its pane, the line under the prompt, its toasts and its read loop go (the window's header and Notifications say the
same). So nothing of the board runs in Claude Code's process.
Why: the maintainer, 2026-10-29: "can't wait to get rid of this laggy devboard plugin/mod, btw /devboard command
could stay, just cut out the sidebar UI from it, what else remains?", then quiz "Only /devboard".

A click on a list's row expands it in place, its whole text under its title, one row open at a time. No window opens
over the board. Why: the maintainer, 2026-10-29, on round 3's live window, where a row opened a floating window over
the rows around it: "why not expand the row on click?", then quiz "Expand in place".

The window's top is two columns. On the left are Runners, the builds' callout and Stuck, only as wide as Runners needs
(about 450 pt). On the right is Usage, which takes the rest, so both end at about the same height. Notifications,
Errors and everything after them run full width under both. The whole board stops growing at about 1,400 pt,
centred in a wider window, so the week chart tops out near 850 pt. Below about 1,000 pt it is one column again.
Each runner's Pause and Session are icon buttons at the row's start, 24 × 24 pt, named on hover. Session is always
there, greyed while nothing builds, its reason on hover. Why: the maintainer, 2026-10-29, on round 3's live window:
"this card has a lot of space, if we remove text from pause/session buttons, and move those buttons to the start of
the row, with some disabled depending on the case ... we can fit the usage card in the right side", then quiz "Two
columns", then "maybe adaptive?". The cost, said to the maintainer, is that at 1,100 pt wide the week chart is about
half as wide as now (about 500 pt). Then, on the built window, about 1,700 pt wide, its chart was about 1,135 pt. The
space under Usage was empty with Notifications and Errors open. The reply: "I thought chart would not be that wide
also all that empty space", then quiz "Rest below, width cap".
Was: the left column also held Notifications and Errors, and Usage took all the width they left.
Then (2026-11-03): Session is greyed while no Claude session runs, not only while nothing builds. This holds on
the Runners rows and on In flight. The hover names the step ("No session runs in Check."), or gives the read error
when the session list cannot be read. Clean up is greyed while nothing is idle ("No idle session to clean up.").
Was: In flight's Session and the Tools row stayed on through Check, Push, Merge and Release, and each press only
added a red note. Why: on 2026-11-03 a press of Session during a Check gave only red notes; the maintainer's quiz
took ~/.pr-watch-dev/mockups/board-window/session-greyed.png as drawn. Item: devboard-session-greyed.
Then (2026-11-04): the content is at most 1,100 pt wide, centered (was 1,400). Why: the maintainer, 2026-11-04
02:11, in full screen: "can the content be less wide in full screen?", then "ok" to 1,100 pt.
Usage keeps its four figures two by two at that width (the maintainer, 02:32: "2 two by two").
To fit in its 604 pt card, each figure's note goes under its value (the maintainer, 02:53: "1, note under the value").
Then (2026-11-08). The top is one column, Usage first, then Runners and the builds' callout; no drag. It was two
columns from 1,000 pt. Why: the maintainer, 11:39, "I hate the vertical split in two columns, both barely fit, move
the usage on top".
Then (2026-11-08). The figures sit in one row of equal cells (5-hour window if any, This week, Calendar, Runs out). A
card under 700 pt and the top bar's popup put them in one column. Each note stays under its value. Why: the
maintainer, 11:41, "these could be stacked vertically, instead of a L shape This week > Calendar > Runs out" and
"after we get rid of the split, these could be horizontal, no Runs out on a second row".
Then (2026-11-08). The plan name is the login's `subscriptionType` plus the multiplier of its `rateLimitTier`
("Max 20x"). Why: the maintainer, 11:57, "Max 20x, from tier".

A runner's state word on the Runners card puts a pause by you first: "Paused by you · 17:48", amber. This holds even
when the runner is also set to stop after its item (the Pause stops its session now). One colour per meaning: green
is building, amber is paused or stopping, grey is waiting (the gate's "Waits for room" too). The header's buttons say
what they act on: "Pause all", "Resume all" (once every runner is paused by you), "Stop all", "Start all". Why: the
maintainer, 2026-10-30, on the live window where a runner paused since 17:48 read "Waiting for an item" and two
paused runners read "Stopping" in green. The quiz pick was "Queue all three (Recommended)".

The window is built from round 3's mockup (branch tools/board-window-round-3; dev/board-window and the pictures in
~/.pr-watch-dev/mockups/board-window). When builds go on again is said once, in the builds' callout ("Room about 07:30"). The
lanes' queues, Usage's text and the chart's ring no longer give that time. The window computes the chart's numbers
(where builds stop, the builds' line, when the week runs out) in Rust, from the read's usage figures. They are not
taken from the terminal board's TypeScript model. The cost, said to the maintainer, is that the runner's gate keeps
its TypeScript model, so the same model exists in two languages. Why: the maintainer, 2026-10-29, on the live window,
quiz: "Yes, build it", "Once, in the callout", "Rewrite in Rust".
Then (2026-10-30): the go-on time is also said where the pause shows. A lane the usage gate pauses reads "Paused for
usage · goes on 18:12". Its next item is amber with the hover "Builds go on about 18:12", and the Usage card says
"Next build about 18:12". The callout keeps it too (the tools item devboard-goes-on). Why: the maintainer, with both
lanes paused: "still unclear from devboard when builds resume, cause they're paused rn", then "yes" to the item,
and, asked about the clash with "Once, in the callout": "Keep it, update 10-29".
Then (2026-11-09): both Usage charts draw the limits of the mode picked in "Builds may use", and each of the eight
modes has its own. Pick another mode and the charts show its lines and marks. Each line's name, value and setting
show on hover. The green go-on ring is back on the Week chart, its time on hover only. Why: the maintainer,
2026-11-09 14:42, on the chart-limits dig: "picked mode but for every mode, I pick another, I see different stuff
in the chart", and "ok" to the ring.
Then (2026-11-14). The usage gate's hold has one word, "Waits for room · <time>", in grey on every card. Those are
Runners, the lane header, the queue row, In flight, the band and Usage. "Paused" is only for the maintainer's own
pause. This replaces the amber "Paused for usage · goes on 18:12" of 2026-10-30 and the "builds held" pill. The
gate's wait is grey everywhere, which ends its amber exception. Every card reads the hold from one source, the gate's
own file `state/gate-held.json`, not from runners' log lines. Why: the maintainer, 2026-11-14 04:12, "yes on ux1",
after 04:08, "1. what names list them". The dev chat took the Recommended pick, "Waits for room · <time>" in grey
everywhere, while the maintainer was away. Tools item `waits-for-room`.
Then (2026-11-14). The devboard gets a parts picture and a rule test. The picture is in
`dev/board-window/tests/look.rs` and shows every shared part in normal, hover, disabled, busy and error. The test
refuses raw colours, raw sizes and `TableBuilder::new` outside `theme.rs` and `tables.rs`, and its allow-list only
shrinks. Why, the maintainer, 2026-11-14 04:08, "3. yes". Tools item `devboard-parts-rules`.
