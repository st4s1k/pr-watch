# Dev board: a Claude Code mod that shows everything the development flow runs

The maintainer (2026-10-04): "now we need a dashboard for the development flow =) add it to the queue, I want to see
all the watchers, agents, everything running". Then, on Claude Code's mods: "it might be worth looking into claude
mods newly introduced, to avoid building a separate app", and "yes on devboard mod".

Tools-side, not pr-watch: it names this Mac's paths and is never shipped. Built by a session opened in
`the pr-watch clone` with the `/create-mod` skill (its rules, gotchas and template), in
`dev/devboard/` (a plugin folder), not by the runner: the runner builds pr-watch only.
Build after the weekly usage reset (Mon 08:00), not on the last points of a week.

## What it is

A mod (Claude Code 2.1.287+): one hooks module (`hooks/register.tsx`, TypeScript since 1.0.0, the board drawn by one
TSX component per part in `hooks/components/`) that Claude Code runs inside the session. No server, no port, no HTML
page. It shows in the terminal (IntelliJ's too) and in the Desktop app's Code tab; text only (Box,
Text, Button), so both draw it. Rejected: a stdlib HTTP server with its own page (the first version of this spec):
a second app to keep. Rejected again (2026-10-05) after a web mockup (`restyle-devboard-reference.png`) and a test in
IntelliJ's built-in preview: the maintainer, "now I want the devboard to be terminal only, do the best you can". The
pane takes that mockup's look as far as the terminal allows: round-bordered cards, tinted banners, columns when wide,
true-colour Raster bars with a moving light while a step runs. In Ghostty the bars are block glyphs and the week a
chart (specs/board-ghostty.md, 2026-10-12); every other terminal keeps the box-drawing bars.

- **One reader, in the board** (2026-10-07; specs/plugin-architecture.md, the long run: "its readers (board/*.py)
  move into it, so the board reads the runner's state typed and without a Python process every 5 s"):
  `hooks/reader/` reads the runners' files and processes and gives every number the board shows, typed
  (`hooks/model.ts`). It reads through one Io that `register.tsx` makes from `$` ($.fs, $.process.run: ps, git, tmux,
  lsof, tail), each command once per read; live.log (past 2 MB: its last 1 MB), long transcripts and a queue.log
  past 4 MiB (more than one read takes) are read from their end with tail, a session's cost from where the last read
  stopped; the caches it keeps in state/ are written whole (a temp file, then mv). `usage/usage.py` stays Python (the
  usage hook and the gate use it too), run at most once a minute. The same read runs by node in
  `devboard/progress.mjs` (`board/progress.py` hands it its arguments, for the progress skill). Before 2026-10-07 the
  board ran `progress.py --peek --json` every 5 s and only drew. The runner's state files as it writes them are
  described once, `hooks/statefiles.ts`, shared with the runner's parts in TypeScript (`runner/ts/`,
  specs/runner-typescript.md): tests-job.json so far; a field of another type reads as none.
- **Only where it belongs:** it registers its commands and starts its timers only in an interactive session whose
  folder is `the pr-watch clone` or `dev/` (`e.isInteractive`, `$.session.cwd()`; the
  maintainer, 2026-10-05: "I hope I could open the dashboard from pr-watch-tools repo"), or a folder under them
  (`pr-watch/bin`, `dev/runner`; `hooks/places.ts`): a session whose folder had drifted into pr-watch/bin
  lost /devboard (2026-10-10; the maintainer, 2026-10-13: "I think your picks are reasonable"). A sibling with the
  same start stays out (`pr-watch-dev`, `pr-watch-bugs`, `../pr-watch-work/tools`: build folders). Anywhere else (service
  repos, the runner's `claude -p` builds, PR Watch's own review sessions) it does nothing.
- **Loaded:** while building, `claude --plugin-dir dev/devboard`. To keep: install it at user
  scope from a local marketplace in the clone's dev/ folder (`dev/.claude-plugin/marketplace.json`; the self-limit
  above keeps it out of other sessions); each
  change bumps `version`, since Claude Code runs an installed mod's cached copy.
- **A scroll step reuses the board** (2026-10-12, the maintainer: "why is scrolling jagged"): the pane keeps the board
  as last laid out (`hooks/laid.ts`), keyed by the read, the width, the folds, each list's first row, the list
  selected, the picks, the open dropdown, the notifications, the model list, the surface, the theme and the motion
  frame. A redraw that only scrolled the pane cuts a new window from it: 13 ms a step before, about 5 ms after, at 140
  columns. Any change in the key lays it out again; a pulsing border's 4 redraws a second change the frame, so they do.

## Step 1: progress.py gives the pane its numbers; no `/progress` command

The maintainer (2026-10-05): "there's no need for progress command anymore, given that the devboard will contain
development progress details, queue, sessions, everything". The mod has no `/progress` command. progress.py gains
`--json` for the pane, and what the skill did by hand moves into it: release lines cut to the feature's title (the
commit subject up to its first ". "), and when the runner is not running or a line shows a failure, the item, the
test and the first error line from queue.log. The `progress` skill (`.claude/skills/progress/`) stays; it goes only
when the maintainer says so ("let's not rush with deleting stuff").

/progress again, 2026-10-07, as a board command (work.md: "/progress becomes a board command"; specs/plugin-
architecture.md: "/progress becomes a board command that runs without a Claude turn"): the board's own read said in a
few plain lines, the same lines progress.py said (`hooks/reader/words.ts`), no Claude turn and no Python; it remembers
the time of the look (`state/.progress-seen`). Only where the board runs; elsewhere /progress goes on to the skill.

/progress in named sections, one line per thing, 2026-10-07 (the maintainer, on a /progress: "jumble of words, would
be nice to have some formatting", then "yes" to the layout kept in `specs/progress-format.txt`): the header (PR Watch
dev · the time); "Released today: N (first to last); the last three:", time, version and title in columns, newest
first (`--since` and `--all` count from their time, "since yesterday 22:00"; the board still marks new what came
since the last look); Running now, a row each for Build, Tests, Tools and Bugs (a stop or a pause first; Errors last,
when an error came back after its fix shipped this week), the label
in a fixed column, a second indented line only when needed (what waits in a runner's list and inbox when it builds
nothing, a failed test, the watchdog); Needs your answer, numbered: the groom's asks ("Drop bug "…"? Fixed in
37281a8.") and every parked file of `dev/queue/parked/<lane>/` with its why as its question (`reader/needs.ts`; a cut item is
archived, not asked), said once when the groom asks about it; Usage in one line, the gate's words on a second when
both do not fit. A section with nothing in it is left out; a line is at most 100 columns, a title cut with "…" to the
room the line leaves.

## Step 2: `/devboard`, a pane that stays current

`/devboard` opens a pane (beside the transcript in a wide terminal, above the prompt otherwise), read again every
5 s while it is open, nothing while it is closed. Its own ✕ or Escape closes it; no Close button (the maintainer,
2026-10-07: "there's already an x there, why do we need close"). Its top line: its name and live time, no buttons.
Under it the RUNNERS card across the board, its title line ending with [ Pause ] [ Stop ]; stopped by you, [ Start ]
(specs/stop-start.md; the maintainer, 2026-10-13: "put pause/stop in the top right corner vis-a-vis RUNNERS label").
It holds two cards, one under the other, each as wide as it allows ("so one card contains two cards"): NOW, each
runner's state (below), and SETTINGS, their session settings (below). Each In flight card (the runner's, the bug runner's, the tests runner's, the tools') has its
own [ Pause ] beside [ Watch ]: that runner only (`run-queue.sh pause <runner>`), [ Resume ] while you paused it, the
card saying "‖ Paused by you since 21:04 · goes on where it stopped at Resume" (the maintainer, 2026-10-09: "I wish I
could choose which runners to leave going overnight"). The tools card of a paused build stops its clock and says "paused · 22 min built"
in amber (the maintainer, 2026-10-17: "build is paused why does it show 1178 min building?"); Resume adds the held time to
state/tools-flight.json (`held`), so the count goes on from there. One block each:

1. **Runner**: running or stopped (tmux `pr-watch-queue`), its last line, waiting at the gate for room and until when.
2. **Watchdog**: running or not (tmux `pr-watch-watchdog`), doctor sessions in the last 12 h (of 3, the lane with
   most), its last line (specs/watchdog.md). Each lane that used all 3 is a Stuck line: "tests job: 3 of 3 doctors
   used, next free at 17:09", amber while that lane runs, red (and an Errors row) only while it is stopped or stuck, as the
   watchdog sees it (reader/doctors.ts).
   The NOW card holds the runner's, the bug runner's and the tools runner's state, one line each, in columns (the
   maintainer, 2026-10-13: "can the runners be stacked vertically? so that their indicators line up"): the names
   padded to the longest shown, the states at one x, the shares right-aligned in the last column ("< 1 %" lines up on
   its "%"), each runner's Pause and Session two columns after its % (the maintainer, 2026-10-27: "Buttons after the
   %"); then the others' share, then the watchdog's line. The state column is at most 30 wide: a longer state, or one
   on a narrow board, is cut with … and shows whole, wrapped under it, while the pointer is on it; never the name, the
   share or a button is cut; with no share read yet, no last column; a runner the board does not show has no line. The
   states: "building", "waiting for an
   item", "stops after this item", "restarts after this item", red "stopped", amber "not running"; specs/tools-runner.md).
   Each runner says "paused by you" with an amber dot while you paused it: the RUNNERS card's Pause (state/PAUSED) or its
   own In flight card's (state/PAUSED-<id>); one stopped or not running says that instead (the maintainer,
   2026-10-10: "maybe here should be displayed as paused"). The health check's pause leaves the words as they are.
   After each runner's state, what it used of the week so far by its own sessions, then the others' (the maintainer,
   2026-10-10: "I want token consumption percentages on all 3 runners"): "● runner        running   ≈ 31 %",
   "● bug runner    building   ≈ 9 %", "● tools runner  building   ≈ 4 %", "  others                ≈ 6 %". A runner's own sessions are its build, fix
   and rebase sessions (the runner named on the second line of their sessions/<time>-<label>.txt.how); "others" are
   the rest (the watchdog's doctors, the errors triage, the groom). Each session counts its transcript and its agents'
   logs (usage/buildcost.py's way, never queue.log's "M units since"), only the replies since the week's start (the
   reset less 7 days, or a refill), once even when it went on in a second answer file. In % of the week as the Usage
   card counts it (units over usage.py's calibration), "≈" while the card's numbers are an estimate. Kept per session
   in state/.progress-shares.json: a read reads on only what grew; a session that ended (no live process behind its
   .pid) keeps only its sums and is not read again; a session read for the first time takes a few log parts a read,
   and the shares show once every session was read once. A new week starts the file again; a reset time that moved by
   seconds does not.
3. **Being built**: the item, minutes in, its latest note (live.log), the session's cost so far.
4. **Being tested**: the commit, minutes in, expected end, a failed test the moment it fails. Log on a run that
   failed (2026-10-07; the maintainer: "is there a way to see the suite log in devboard? as a popup if it is supported
   maybe?"; the API has no popup, a second pane that takes the keyboard is the closest) opens "Suite log · vX.Y.Z":
   what failed first (each failed test or check, the last frame of its traceback and its first error lines; the
   rerun's when it ran and failed, else the full run's), then the whole log, scrollable; Escape or Close closes it.
   The board reads it from `sessions/suite-<sha7>.log` (`hooks/reader/suitelog.ts`). Pause beside the card's title
   (2026-10-15; the maintainer: "build the pause button and pause it for tonight"; `run-queue.sh pause tests`): the
   suite running now ends and none starts until Resume, which tests the newest release; the card says "‖ Paused by
   you since 03:18 · tests the newest release at Resume" (since 2026-10-24 the Tests heading says "job paused", see Lane headings).
5. **Sessions**: every `claude -p` the runner started (build, fix, rebase, doctor) with its label, pid, minutes,
   cost (from the runner's own records: `claude agents --json` does not list them); the other Claude Code sessions
   in pr-watch's folders (`the pr-watch clone`, its dev/ too, and the work folders, `pr-watch-work/<name>`) from
   Claude Code's own session records, `~/.claude/sessions/<pid>.json`, each while its claude process runs (folder, busy or idle; `claude agents
   --json` is off where Claude Code's disableAgentView setting is on); the title counts the runners as busy too, the rest as one line "+ N other Claude sessions on this Mac" (the maintainer, 2026-10-05:
   "why does my devboard show sessions unrelated to the pr-watch?"); the installed PR Watch's own sessions (its reviews
   and channels) are not on the board (the maintainer, 2026-10-06: "why do we track PR Watch (the app) sessions? it is
   not related to the development pipeline"). An End button on the runner's own sessions, which asks first (`$.ui.ask`).
   The maintainer, 2026-10-15: "I want normal, descriptive names/suffixes", "I wanna be able to hover and open on
   these as well", "expand that and see all session, inspect them, end them if eneded, or ask you to end them,
   clean-up", then "Yes, build it": (1) each of your sessions lights under the pointer and a click opens it live in a
   Ghostty window, as a runner's does (`runner/follow.py` by pid); (2) "N other Claude sessions on this Mac" is a blue
   › line that opens them, listed the same way: name, folder, state, age (folded at first, kept with the cards' folds);
   (3) End on each asks first and ends that pid only while it is still that session, the agreed live rule: its process
   runs, its record names that session id, it started no later than the record (`runner/endsession.py`; the reader
   lists a record only by the same rule); (4) Clean up on the card's title, shown while there is one, ends every idle
   session of yours whose name was not given by hand, after one question that lists them: never a busy one, one named
   by hand, the board's own or one outside the development folders (`hooks/cleanup.ts`); (5) the runners start their
   sessions named by job with `claude --name` (`runner/ts/session.ts` sessionName): pr-watch-build (the feature
   runner's build, fix, rebase and groom), pr-watch-bugfix, pr-watch-tools, pr-watch-docs, pr-watch-triage,
   pr-watch-doctor; (6) a session whose name Claude Code made up (nameSource "derived", like pr-watch-e0) shows the
   first words of its first request in place of that name, from the start of its transcript
   (`~/.claude/projects/<folder>/<sessionId>.jsonl`; `hooks/reader/firstask.ts`).
6. **Queue**: the runner's queue as it works it, with size and kind, titled with its counts ("1 building · 29
   waiting"; 2026-10-07, "Queue, not Next up", accepted: "ok"): its first row the item being built (a spinner,
   "building"), the rest numbered from 1; **Bugs** the same for the bug runner, and **Tests** for the tests runner's queue (below). Each
   reads its lane's folder of item files first (dev/queue/<lane>/: app, bugs, tests; the tools' lane: tools), one file per item, in
   groom.py's order (`hooks/reader/order.ts`, `hooks/reader/queuefolder.ts`); WORK.md, dev/tests-work.md and work.md are never read. How many items each shows
   (2026-10-09; the maintainer: "also want a dropdown selection of how many items per queue I see for regular build
   and bug build, but the tool build queue should occupy dev tools height + the same selector"): a dropdown in its
   title line before its ▲ ▼, "QUEUE  1 building · 29 waiting          4 ▾  [ ▲ ] [ ▼ ]": 4, 6, 8, 10, all; 4 at
   first; no blank rows; ▲ ▼ only when items are hidden, and they, the wheel and the keys move by the rows shown. The
   title line lies over no hit layer (one over its words only), so its buttons take their own clicks. The dropdown is
   the board's own, as the settings lines' are (below). The pick is kept across reloads ($.state, `hooks/listsio.ts`).
   Every list is drawn by one list card, `hooks/ui/List.tsx` (2026-10-12; the maintainer, on the tools' Queue over
   their Done: "why different style lists", "should inherit same parent", then "yes" to one parent for all five
   lists): each lane's Queue and Done and Released have the same title line (the title and its
   words, the dropdown, the ▲ ▼ only when the list holds more than it shows: "the parent component should display
   arrows conditionally when there are more items in the list than shown"), the same blue border once selected and
   the same empty line; a list gives only its items, its rows and its words. Each queue (Queue, Bugs, the tools'
   Queue) fades what the limits will not reach (2026-10-10; the maintainer: "I'd color the queued items with yellow
   that might not make it into the current claude session limits", "or just fading them", then "yes" to a divider):
   each item is expected to cost the middle own cost of the last 10 builds of its size and kind, else of its size,
   else of all (each build session and its agents, usage/buildcost.py's way; its size and kind from its item file in
   dev/queue/<lane>/ or done/<lane>/), once for each part left of an item built in parts; the item being built what it still
   needs (its cost less what it spent, at least a quarter of it). The runners take their items in turn, the costs
   added up in that order; a runner stopped, off or paused by you (state/PAUSED, state/PAUSED-<id>) takes none, and
   its list gets no line; Resume gives it its turns again (the maintainer, 2026-10-12: "if I turn on two runners,
   there should be more faded in one runner"). A pause here takes its item and the ones after it out of their
   runner's turns, the other queues getting the room (2026-10-14: "manual pauses should affect that estimate"). Where
   the sum
   passes what is left of the 5-hour window, a dim line "── window resets 03:50 · ≈ 6 % left ──", the items under
   it dim; where it passes what is left of the week, "── the week runs out here · resets Mon 08:00 ──", the items
   under it dim grey. With the gate on, a line where builds pause, over the first item whose build does not fit under
   the pause (the gate looks before a build starts; one started under it runs to its end, and a build in flight goes on).
   The pause point climbs while the items before an item build: each item starts when the items before it in its own
   runner are built, each in the time the last 10 builds of its size and kind took, else of its size, else in its
   runner's usual build time (the middle of its last 10 builds; the In flight card's "of ~N min" the same: an M bug is
   no S; once for each part left; the item being built its time left), and is under the line only when the use
   before it (what the builds that start before it cost, in any runner, the builds in flight first, each part of an
   item at its own start) plus its own build's cost no longer fits under the pause point at that start, as the
   runners' gate (`hooks/gateroom.ts`: room for the next build, the maintainer, 2026-10-13: "yes"); none that
   starts in the week's last 12 h (the maintainer,
   2026-10-13: "ok" to each item's expected start, its time when that item really starts). It says when builds go
   on: "── builds pause here · go on ≈ Tue 09:00 ──", when the pause point (the calendar plus the points, about 14 %
   a day) climbs over what the items above it and its own build cost, to the nearest 10
   minutes, never before that item's start; each queue its own time; the calendar exact from the pace line (where it starts and ends), as usage.py's gate looks, not the
   whole % it prints; the week used with its tenths when usage.py says them ("37.4 % with this Mac's use since it
   reached 37 %", as the gate counts it; 2026-10-13). "· no pause from Sun 20:00" instead when the week's last 12 h
   come first, or with no calibration (the maintainer, 2026-10-12: "really 10 items for the whole week?"). It also
   says when builds start to wait: "── builds pause here from ≈ 02:15 · go on ≈ Tue 03:40 ──", where the zig-zag
   (this week's usual pace) first meets the pause line, the same figure as the Day view's (its day when not today; the
   maintainer, 2026-10-13: "y" to both times); "── builds wait now · go on ≈ … ──" while builds wait now; left out when
   the zig-zag does not meet the line, meets it only after builds go on, or with no week series read. A narrow card
   drops that time before the go-on time. Budget mode keeps its words. The week's
   line stays, only over the first item 100 % of the week does not reach. A line is left out when a later one
   (window, pause, the week's end) falls on the same item or before it. No line when everything fits; never amber
   (amber is waiting or blocked). The
   lines are rows of the list and scroll with it; a narrow card drops a line's last parts. Each item's ≈ % of the
   window is in the read (`window_pct`) for a surface with hovers; the board has none. Waiting on the side, under the two top
   columns: the inbox, flaky tests (flaky.log: the distinct tests
   of the last 7 days, by each line's own date, and the last of them; no row with none; 2026-10-13), and the groom
   (runner/groom.py, state/groom.json): what it asks you about, else how many items it dropped and when. An ask whose
   item is in no queue folder any more (dev/queue/<lane>/ or parked/<lane>/; say dropped by hand) is
   not shown here nor in /progress (reader/asks.ts); the next groom starts its record afresh. Last, the daily docs
   sweep (runner/docsweep.py, state/docsweep.json; reader/docsweep.ts): "Docs  2  queued · last 07:10", the count
   the pages it queued a fix for, grey (the runner builds them; nothing waits for you); "no daily sweep yet" before
   the first.
7. **Releases**: newest first, with time, title and cost; 3 until more are picked.
8. **Usage**: % of the week and of the 5 h window, against the pace line (the calendar, or from a refill), the
   gate's points (gate.json, 0 by default) and what it does: "on pace" or "2 % ahead · on pace again about Thu 14:20",
   and "no pause from Sun 20:00" (the week's last 12 h never pause; 2026-10-07). The card (2026-10-09, the maintainer:
   "can you make something like this for the week under the 5 hour"): the 5-hour line and bar, then the week's in the
   same shape, "Week  44.0 % · 16.0 % ahead" (one decimal, 2026-10-20: the week, the calendar and the gap add up) over a thin bar with the calendar ┃ and the pause ┇; then grey lines led by
   their marks: "┃ calendar 28 % · resets Mon 07:59", then one row, "┇ Builds may use [up to the calendar ▾]" (2026-10-15,
   the maintainer: "maybe a dropdown with usage modes ... put them together somehow beautifully", then "yes" to
   mockups/usage-onemode; build: `specs/board-ghostty.md`, "Builds may use"), under it the choice's box ("25 % ▲▼
   ahead at most: pause at 53 %"; the calendar's second box "5 % ▲▼ lower to go on: at 48 %") and a line of what it does
   now, two spaces in ("pause 53 %", "Thu, Fri left: 16 % stays yours · builds stop at 84 %", "builds never wait"), then
   "no pause from Sun 19:59". The dropdown's menu says each choice's effect now: "the whole week · they never wait",
   "auto · keeps your 7.6 % a work day, the rest evenly" (first), "all but my work days · 8 % a work day: stop at 84 % now", "all but a fixed share · 20 % kept: stop at 80 % now", "up
   to the calendar · 40 % ahead at most: pause at 89 %", "their own budget · 40 % of the week, spread evenly", "their
   own rate · 5 % a day, no catching up". A line that does not fit wraps or drops its last part; the box stays.
   The Day view's room (2026-10-13, the maintainer: "would be nice to see the hysteresis visualized in the chart",
   then "the mockup looks fine for now", to the gate-room mockup): at now, on the dot, at true size on the chart's
   scale, a bar of what the running builds still need (the week's tone), then the next build's cost on top, as the
   runners' gate counts them (gateroom.ts), from the week used in hundredths (the hours' last point), as the gate
   reads it. Green when its top fits under the pause line; red when it waits, with a dotted line to an amber ring where
   the pause line reaches that top, its time (to the minute, as the runner's "waits for room · about 03:40") in amber
   in the hour row, in place of the hours it covers; the pace's time gives way when the two would touch.
   Under the chart: "next build fits" or "next build waits till 03:40". No minimum size: the colour and the ring carry
   a small build, its colour on every pixel row it touches. The next build: the first waiting item of a runner with no build in flight, else of any,
   of the runners that take turns. No bar with the gate off, in the week's last 12 h, or with no next build.
9. **Log**: queue.log's last 30 lines, new ones on top.
10. **Errors** (2026-10-06, replacing the hand-over of PR Watch's new error records to the board's session; the
    maintainer: "I wanna see errors acked in devboard and the status of their processing, and I want to be able to
    purge ... those that have been processed"): the records the runner's errors loop triaged (run-queue.sh errors,
    state/errors.json), folded to one line ("3 handled today · 1 in progress"); open, newest first, "HH:MM  severity
    message" and under it "→ <what the triage decided> · <where it is>" (for a bug: queued, building, shipping, fixed
    in vX.Y.Z, parked, dropped; else done). A bug dropped and queued again under a new title (2026-10-13) is followed
    under that title and says it: "→ bug queued: <new title> · fixed in v1.152.2". × on each finished one
    (`errorwatch.py --clear <id>`), Clear done (`--clear-done`). A runner's own red error (2026-10-26; the maintainer:
    "Errors, sorted, and I'm told") is a row too, no longer a red Notification: a stop of the runner or the bug runner,
    an inbox file not applied, a Stuck row (`runner/ts/runnererrors.ts`; source "Runner", "Bug runner", "Tests runner"
    or "Stuck"), with "→ queued: tools bug <title>" (or already, network, known, other) under it; the dev chat gets one
    line for each: "Error: <source>: <what>. Queued: tools bug <title>.". Notifications keep releases, test results,
    costly builds and, amber (2026-10-29; the maintainer: "I wanna see as much progress as possible on mac first"), a
    system the daily run of the three systems found red on main's head, once per system and sha
    (`hooks/reader/redsystems.ts`, from the run's line in queue.log).

11. **Dev tools** (2026-10-07; the maintainer: "so it's like a queue, let's add a card for it and an in flight at the
    bottom", then "I want to see the inflight and the queue of the tools features I asked for, also hide all the tool
    stuff ... into a spoiler", "tools should be at the bottom, below sessions"): one fold at the very bottom, below
    Sessions and the log, folded at first to one line, "▸ DEV TOOLS  building: <item>     1 parked · 3 waiting"
    (the items the tools runner parked in dev/queue/parked/tools/, amber; after the board loaded a
    newer version, "devboard updated to <v>" first, until the read after the next). Open: their lane, as the lanes
    above (2026-10-09; the maintainer: "you can move the queue for dev tools below the in flight dev tools and get rid
    of the fit option, make it as any other queue"): their **In flight**, "dev/queue/tools, built by the tools runner" (or
    "built by hand"), the item being built, from dev/queue/tools/ (its title, size and kind, its stage; never a branch) and its stages
    Build, Check (tests and the type check), Merge (into the live folder), Live (the runners after their restart; the
    board reloads by itself); under it their **Queue**, dev/queue/tools/'s item files (never through PR Watch's queue), its first row
    the item being built, with Queue's dropdown, 4 at first; each as wide as the fold. Whoever builds writes
    `state/tools-flight.json` at each stage (`runner/tools-flight.py`; the tools runner, specs/tools-runner.md, or by
    hand with `--by hand`); Merge and Live are held (‖) while they wait. An item whose stage is done is no item in
    flight: it shows under Done. Nothing in flight, why the tools runner builds nothing, in one line ("Tools runner
    paused by the usage gate · room about 06:59", "Tools runner stopped at 02:10: no worktree"), "Nothing builds now."
    while it runs (2026-10-20). No Watch of its own: the tools runner's sessions are on the Sessions card ("tools build · pid …").
    What went live (2026-10-12; the maintainer: "I don't see what was delivered by the dev tool runner", then
    "yes" to a "Last done" line and a Done view of today's items): their In flight card ends with "Last done <title> ·
    15:30", the newest today, like the build lane's "Last release", with an item in flight or not (a long title is cut,
    never the time); under their Queue, their **Done** (2026-10-21; the maintainer: "can we have this not time
    erased, but a button [Mark all as seen]"), as every lane's (below, the lane headings); pressed, its time kept in
    `state/lane-tools.json` for every session; Last done stays. Read from the `queue` branch's "done: <title> (<sha>)" and "part: <title> (<sha>)" commits since the earlier of the press and
    midnight, at each commit's time (when it merged, and so went live: the board reloads by itself), (`hooks/reader/toolsdone.ts`); an item in flight that waits for the runners' restart to go live
    is left out till then.

Watch (2026-10-07; the maintainer: "I don't like the expanded layout look, usage occupies so much empty space", then
"ok" to the mockup): a card of its own, its runner's session (what it runs on, its minutes and cost) and its last
steps; under its In flight card (2026-10-24; before, wide, across the full width under two columns).

Every card folds (2026-10-09; the maintainer: "I don't want show/hide I want to be able to click the header of any
card and collapse it"): a click on a card's title line, or the border over it, folds the card to that line; another
opens it. The five lane headings, each lane's In flight, Queue and Done, the three Watch cards, Usage, Released,
Waiting, Stuck, Errors, Notifications, Sessions and the log: every card with
a title line (the banners have none). A dim ▾ (open) or ▸ (folded) before the title says it folds (the maintainer,
2026-10-13: "add an arrow before the cards title indicating that it's hidable"); the title line keeps its words, "▸
QUEUE  3 waiting". No Show or Hide button is left. A button on a title line keeps its own click and never folds:
Pause, Watch, Log, a list's dropdown, a Done's Mark all seen; ▲ ▼, Clear done and Mark all as seen (Notifications)
show only while their card is open, and a folded list is not selected. Watch and Log open their own card and close it again,
their label kept; each opens its card unfolded. Which cards are folded is kept in the board's own store
(`hooks/foldsio.ts`), for every session and past a reload, each click writing its own card only; at first Errors, Notifications, Sessions and the Tools lane
are folded, the rest open. The click's row: a card's hit layer says the row it was clicked on; with the pane
scrolled, the layer starts at the card's first row in view, so the card's row is that plus the rows above the window
(`hooks/headclick.ts`): a title whose border is scrolled away still folds.

Released and Waiting (2026-10-09, replaced 2026-10-24 by Lane headings below: Released shows 3 at any width, Waiting is one line of the top group; the maintainer: "there's also some extra space here ... below usage, above bugs
queue", then "yes, queue it, let's try" to the sketch): wide, the side column is Tests job, Usage, then Released, and
Released shows as many releases as reach the bottom of the left column (In flight, Queue, Bugs in flight and Bugs as
they show now), never fewer than 3, no blank rows (`hooks/fit.ts`), until one is picked from its dropdown (4, 6, 8,
10, all, kept like the queues'; shut, before a pick, it says the rows it fills, "7 ▾"); its ▲ ▼, the wheel and the
keys move by that many. Its title
says "1 new since you last looked · 1–6 of 20" where it fits, else "1 new · 1–6 of 20", else "1–6 of 20". Waiting
("Waiting on the side") runs alone across the full width under the two top columns. Narrow: one column, Released
after Usage, 3 at a time until a pick, as before.

Each queue under its own In flight card (2026-10-09, still true; the side column went 2026-10-24; the maintainer: "can you put build queue under the build in
flight and bug queue under bug in flight", then "yes" to the mockup): wide, the left column is In flight, Queue, Bugs
in flight, Bugs, each as wide as the column and as tall as what it shows; the side column stays Tests job, Usage,
Released, and Released reaches further down now that the left column is taller. Watch stays under the two top
columns. Narrow, one column: In flight (its Watch), Queue, Bugs in flight (its Watch), Bugs, Tests in flight (its Watch), Tests, then Tests job, Usage,
Released and Waiting.

One In flight view and one queue view for every lane (2026-10-09; the maintainer: "reuse the views for the inflight
and queue for build, bugs and tools", "the stages can be configurable for that common in flight component, template
design pattern or something like that"): a lane is its In flight card over its queue, as wide as each other; the
board's lanes are the runner's, the bug runner's, the tests runner's and the tools', each under its heading. Each lane is one
definition (`hooks/lanes.ts`): its title, its stages (`hooks/stages.ts`: each its key, name, what it waits for, what
it says once done, how its time reads, its share of the bar), its reader of what the card says now (its runner's
state beside the title, why it stopped, what it says with nothing in flight), its edge, its Pause, its Watch and its
queue. One component draws any definition (`hooks/components/Lane.tsx`): the title line, Pause and Watch, the
runner's notes, then the item, its kind and cost, a "now" over the journey bar, and the lane's stages in its order,
a card each where wide (none stuck) and a line each where narrow; a stage its reader does not give waits, with its
definition's words. A new lane or a new stage is a new entry, no new component.

With nothing in flight, a card says what its runner waits for in place of "Nothing builds or ships now." (2026-10-12,
the maintainer, on that line while the runner waited for the bug runner's release: "would be nice to know why";
`hooks/runnerwait.ts`). The runner's card, first that holds: stopped ("Stopped at 13:25: the queue is empty.",
"Stopped by you.", "Not running."); the ship lock ("Waits for the bug runner's release v1.154.3." over "Since 13:25.
Then it pushes the queue change."); nothing more when its own Pause line says it; paused by you ("Paused by you."
over "No build starts until Resume."); the health check red ("Paused: no network." over "It goes on by itself when
the health check is green."); the usage gate ("Waits for room · about 09:00." over "Looks again 14:05.", the
time's day only when it is not today). Each line whole on a card 60 columns wide. "Nothing builds or ships now." only when it has nothing to do.
The bug runner's card says its lock wait the same way (its state then "running", never "waiting for a bug"). The
lock wait is read from the runner's own last line in queue.log (`hooks/reader/lockwait.ts`): the runner says it once
("  waits for the bug runner's release v1.154.3, then pushes the queue change"), again only when another took the
lock meanwhile, and nothing more until it has it; a doctor's push says "  a doctor waits for …", so no runner's card
shows it. The lock keeps who holds it and for what beside its pid (`state/.ship.lock/for`: "the bug runner: release
v1.154.3", "a doctor: push and release of abc1234", "the runner: queue change"; `runner/ts/hold.ts`).

The journey bar is one unbroken bar with a blank line above and under it (2026-10-12, the maintainer: "the thick line
has it's issues, lack of spacing around", "what is the now gap?"): the running stage's fill ends at now, with no
cell or mark of its own, and the "now" word over that column marks it (a held stage: the word over its start). The
blank lines: one between the facts line and the "now" (or the bar, when nothing runs), one between the bar and the
stages. The same on every lane's card and in every terminal.

Each In flight card's cost is its build session's own, its agents' too (2026-10-10, with the runners' shares): the
running build's so far, else the build that answered READY with the item's commit or its title (a tools item has no
commit: the tools runner's newest READY); a tools item built by hand has none. Said in % of the week as the Usage card counts it, against what a build of its size and kind
usually costs on its own (the middle of the last 10, as the queues' fade): "this build ≈ 2.1 %, usual ≈ 0.8 %",
amber at twice the usual or more. While the week is not calibrated, in M units as before.

The Build stage of an item handed to its check shows its own build's times, "40 min · 11:00 – 11:40 · ready": its
start to its build session's READY, both in its own lane (`hooks/reader/buildspan.ts`). Its READY names its commit,
or is the last READY before its check whose commit has the same subject (the runner moves the commit onto main before
the check; a fix keeps the subject). With none (shipped by hand, its session cut off) it says "✓ ready", no times:
never an older build's (2026-10-15: "Build 216 min · 03:19 – 06:55" on a hand ship, a build from the night before).

The runners' session settings (specs/session-settings.md), a thin box each (its name on the top border, a plan and a build line, a dotted rule, workflows and cloud rows) in the RUNNERS card's SETTINGS card: the runner's sessions,
the bug runner's and the tools runner's: the model and the effort dropdowns (drawn shut as "effort: default (xhigh)
▾"; the model from /model's five rows with their version and line (`hooks/models.ts`); the effort default, low, medium,
high, xhigh, max; "default" saying which: "default (Opus 5.5)", "default (xhigh)", `hooks/reader/defaultmodel.ts`),
workflows a button, on and off; shown at once and written to `state/sessions.json` after the last of a run of picks.
Narrow: the labels go, then the dropdowns take a line of their own. Watch's header says what the running session
runs on.

Every dropdown on the board is the board's own (`hooks/ui/Dropdown.tsx`), never Claude Code's Select (2026-10-10, the
maintainer, on the Select: "that dropdown is horrendous ... allows click on the closed dropdown, but requires enter
for selected option ... plus it expands the card, instead of being displayed over as a normal dropdown"; confirmed
"yes" to "click opens over the card, nothing moves; click an option picks it; the queue cards and the runners' model
and effort pickers"). Shut, it is a plain button, "4 ▾"; open, "4 ▴". A click opens its list right under it, over
the card and the lines below: nothing moves. The pane draws the list last, over every hit layer, so its options take
their own clicks (`components/Pane.tsx`). Each option is a plain button padded to the list's width, on a background,
the pick marked ✓, so no line below shows through. A click on an option picks it and shuts the list; a click
anywhere else, another button, its face again or Escape shuts it with nothing picked (`hooks/dropdownio.ts`,
`hooks/input.ts`, `hooks/state.ts`). As it opens, the focus ring goes to the pick: ↑ ↓ move between the options and
Enter picks; the ring moved off the list shuts it. Near the window's bottom, with more room above, it opens upward;
it never reaches past the board's right edge (`hooks/dropdown.ts`). Not yet tried with real clicks in a terminal: the
build sessions may not start tmux, so how the list paints over the card and whether the ring takes ↑ ↓ wait for that
check.

The In flight cards' edges (2026-10-07; the maintainer: "I want a greeen pulsating border on the in flights that are
actually working"): the runner's, the bug runner's and the tools' pulse green while that runner works (a Claude
session of its own, or a stage running; a build a pause cut off does not count), steady green with reduced motion
(and in the Desktop app), calm while waiting, grey while restarting, red only when it really stopped (the bug
runner's amber while it is off). A border is no Raster: the pane is drawn again 4 times a second while one pulses.
A stage stuck far past its usual time is amber, the card's edge too, "the watchdog is on it", then "Unstuck at …"
for an hour (2026-10-08, specs/watchdog.md).

And one line under the prompt (`$.ui.status`), only while the board is open, or in the board's own session
(pr-watch-dev) even with the pane closed, never in the clone's other sessions (the maintainer, 2026-10-15: "so about
that devboard info in a terminal without a devboard, what's up with that?"), read every 30 s: what is built and tested now and the week's usage, or, the moment it happens, "runner stopped: <item>,
<test>" or "waits for room · about <time>".

Its session's name (2026-10-07; the maintainer: "can the devboard upon start run /rename pr-watch-dev?"): /devboard
names its session pr-watch-dev (`$.command.run`), so messages from other sessions find it by name; the start never
does (2026-10-15: "why is devboard running automatically in this repo?"). When another live session on this Mac
carries the name, the pane asks in place of the board (`components/TakeOver.tsx`; the maintainer, 2026-10-15: "I want
a message saying that a devboard is already running, want to stop that session and restart here?"): Yes stops that
session and takes the name, No closes the pane; there is no pr-watch-dev-2. Kept as it is: a session already named so (a reload, a
resume) or named by hand. The names come from Claude Code's own records, `~/.claude/sessions/<pid>.json`
(`hooks/sessionname.ts`), each counted only while its process runs (`ps`).

Links (the maintainer, 2026-10-09, after a link test in Ghostty, IntelliJ's terminal and Terminal.app: "ok" to
links): the terminal opens them on ⌘Click; Terminal.app draws the words plain. A release's version (Released, and
"Last release" on an idle In flight card) opens its GitHub release page; the commit chip on PR Watch's In flight cards
its commit page once pushed (the hash on main, a new one after a replay over main; before the push GitHub has no such
page, so no link); both from pr-watch's origin (`hooks/links.ts`). The tools have no GitHub: their commit stays plain.
A queue item's title opens its spec, the `specs/<name>.md` its text names after "Spec:", in the tools' folder, when
the file is there (`hooks/reader/spec.ts`); the item being built is painted, so it has no link. An error's message
opens its record's link. A link is the mod API's `Link` inside the run's Text, the same width, cut the same way
(`hooks/ui/Words.tsx`). Every link lies under a hit layer: it opens only where the terminal keeps ⌘Click for itself
(the API docs, of a Markdown's links: "a ctrl, alt or terminal-kept cmd click opens it"); where the terminal passes the click on, the hit
layer takes it as a plain click (in a list, it selects the list). Not yet tried with a real click on the board: the
maintainer ⌘Clicks one in Ghostty and in IntelliJ's terminal once it is live.

## Rules

- Reads only; the actions are ending a session the runner started (asks first), Pause and Resume (every runner, or
  one on its own card), Stop (asks how) and Start, taking finished error records off the Errors card, and naming its
  own session. Park stays a command (`run-queue.sh`).
- No secrets on the page (no tokens, no account e-mail).
- One component per part of the board, no file past 300 lines. Tests with `claude plugin test`, each read given whole
  (`DEVBOARD_READ`, a fixture): each block's words, a stopped runner, a failed test, the End question; the reader's
  own tests read a made-up world (`tests/world.ts`); nothing real runs in a test. `devboard/check.sh` runs every
  check: those tests, the type check (`tsc -p devboard --noEmit`, TypeScript 7, the native compiler, updated to its
  latest release once a day when online, before a check and never during one), the plugin check, the Python
  parts' unittest and the runner's parts in TypeScript (`node --test runner/ts/tests/*.test.mjs`: the plugin's tests
  cannot import from outside devboard/); a failed type check names the TypeScript version that raised it. Each test
  part runs with a temp folder of its own (TMPDIR): a process whose command names it or that works in it, or anything
  still in it, fails the run as "<part> left behind", named, and is stopped or deleted (the maintainer, 2026-10-14:
  "yes" to ending six runner loops left by a test run, and to this check).
- Its words follow `specs/writing-std.md` (the maintainer, 2026-10-07: "you can apply those standards to the mods as
  well and skills, their outputs or displays"): what it draws, its toasts, its status line, its questions, /progress
  and board/progress.py's lines. A control says what it does, one word for one thing, an error says what to do next.
  A line stays as short as it was: the board cuts a line, never wraps it. The queue.log lines it shows stay as the
  runner writes them, because its readers read them word for word. `tests/writing.test.ts` runs the standard's
  sentence check (no sentence over 25 words, `tests/sentences.ts`) on every state the board draws.
- Works at 80 columns (above the prompt) and as a sidebar; checked by eye in a real session in both.
- Done when the maintainer can answer "what is running now, and is anything stuck" from the pane alone.

## Lane headings (2026-10-21, 2026-10-24)

The maintainer, 2026-10-21: "group sections in cards by build, bug, test", yes to the mockup
(`dev/mockups/tests-lane/tests-lane.png`, middle and right panels). The board is one column. The top group comes
first with no heading (the maintainer, 2026-10-21: "sessions and released go into shared, but there will be no shared
heading and no log heading, cause it's on top, the first one"): Runners, Stuck, Usage, Waiting, Sessions, Released.
Then four headings, **Features**, **Bugs**, **Tests**, **Tools** (`hooks/lanegroups.ts`,
`hooks/components/LaneGroup.tsx`), each over its In flight card, its Queue, its Done and its Parked (the cards are
titled In flight, Queue, Done and Parked). A heading is a line, "▾ FEATURES  ● building · 3 waiting · 4 done · 3 parked",
and a dim rule under it.
The state is "● building" (green) or "idle"; "paused" (by you) and "not running" (amber) or "stopped" (red) say so in
their place; then what waits; last how many are done and parked, 0 too (done green, parked amber, else grey). A click on the heading's words folds the lane to that line,
as a card's title line does; a folded lane draws none of its cards. The Tools lane is folded at first.

- The Tools heading says what was built, as the Dev tools fold did: "devboard updated to <v>" first, the stage and
  since when, "nothing builds" or "paused · 22 min built", then waiting, done and parked (from the Parked part, as every lane's).
- The Tests heading says the last run of the tests job where its card was (the maintainer, 2026-10-24: "Last run vX ·
  N failing · M queued"): "last run v1.72.3 · 2 failing · 1 queued", "last run v1.72.2 · passed", "testing v1.72.3 ·
  10 of ~38 min", amber "not running" or "job paused", then its done. Its Start, Pause and Log are on the heading's line, outside
  the hit layer of its words. The running bar and the list of failed test names went with the card; the suite log has
  them.
- Built in 3 parts (2026-10-24: "every section with a queue should have in flight, queue, done (forever until mark all
  as seen), parked (with un park on hover, and park on hover from queue somehow)"). Part 1: the headings, the top
  group, the Tests heading. Part 2: Done in every lane, Mark all seen, "N done" on every heading. Part 3 (built): Parked
  in every lane, Park on a queue row, Unpark, "N parked", and the Parked row gone from Waiting.
- Done, in every lane (part 2; the mockup dev/mockups/board-lane-sections/mock.txt): "▾ DONE  4 since you last
  marked   [ Mark all seen ]" (the words on the line under the title while open, as every list's; never pressed: "4
  today"); a row each, "10-24 15:30  <title>  <commit>", newest first, kept until Mark all seen is pressed, never by
  the day; Queue's dropdown, 4 at first. Mark all seen shows folded too; pressed, the card goes at once and the time is
  kept in the lane's `state/lane-<lane>.json` (queue, bugs or testfix), with the newest release the board
  showed: a release made before the press and pushed after it still counts as new (`hooks/components/Done.tsx`). An empty
  Done is not drawn. Features, Bugs and Tests read the commits their lane's "pushed <sha> to main" lines in queue.log
  name, each live at the next release commit on main (tagged v…), so a tests fix that a features release cut counts
  under Tests; one git log for the three, from an hour before the earliest press or midnight
  (`hooks/reader/lanedone.ts`). A hand commit is in no lane.
- Parked, in every lane (part 3; the mockup dev/mockups/board-lane-sections/mock.txt): "▾ PARKED  3", a row each,
  "10-24 09:12  <title>  <why>", newest first, Queue's dropdown, 4 at first; an empty Parked is not drawn (the heading
  says "0 parked"). The features, bugs and tests parks are the files in `dev/queue/parked/<lane>/` (`runner/ts/park.ts`), the why as the runner
  wrote it, "parked by you" for a Park. The tools'
  parks are files in `dev/queue/parked/tools/` too ("Parked: <time> · <why>" last; `run-queue.sh queuedir park`;
  `hooks/reader/lanepark.ts`). Waiting on the side has no Parked row any more. The row
  under the pointer ends with [ Unpark ] when its text is kept (the
  maintainer, 2026-10-24: "un park on hover"); a click on its last columns puts it back: a tools item through
  `run-queue.sh unpark tools <title>` (the file back in `dev/queue/tools/`), the others through `run-queue.sh unpark
  <app|bugs|tests> <title> <file>` (its text queued at the queue rule's place). A queue row under the pointer ends with [ Park ] where its size · kind stood (not the item being
  built; "park on hover from queue"); a click on its last columns parks it: tools through `run-queue.sh queuedir park
  tools <title> "parked by you"`, the others through `run-queue.sh park - "parked by you" <title>` (nothing built).
  Either way the row moves at once (`hooks/parkio.ts`); an entry whose title is queued again (an Unpark half applied) is
  left out of Parked. No park goes to WORK.md, work.md or main.

## The Tests lane (2026-10-22)

The maintainer, 2026-10-21: "I basically want to take the tests from the bug runner queue and put them in a separate
runner to run in parallel, and not pile up", yes to the mockup. The tests runner (tmux `pr-watch-testfix`, README "The
tests runner") has a lane of its own, under the Bugs lane and above the Tools lane: its In flight
card over its queue (since 2026-10-24 titled In flight and Queue, under the Tests heading) (`hooks/lanes-tests.ts`; the stages are the build lane's, its
stage keys `test-`). It is the bug runner's card in every way but its words: its state beside the title ("waiting for a
test", "building", "stops after this test"), "No test queued. It looks at main every 5 min." with nothing to do,
"No failing tests queued." in its queue, its own [ Pause ], [ Session ] and [ Watch ] (a Watch card, "WATCH · TESTS
RUNNER"), a row in NOW ("tests runner") and a line of its own under Running now in /progress ("Fixes"). The Mac's load never
holds it (the maintainer, 2026-10-22). Its queue is read from `dev/queue/tests/`, its runner block as the bug runner's (`reader/building.ts`'s `laneRunner`, tmux
`pr-watch-testfix`, `STOP-testfix`, `.testfix-idle`, its lines "[testfix] "). The lane headings (Features, Bugs, Tests,
Tools) are another item. SETTINGS has a "Tests runner" block as the others.
