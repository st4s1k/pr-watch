# Tools queue

The dev tools' own queue (the runner, the dev board, usage): built here, never through PR Watch's queue. Same item
format and order rule as PR Watch's WORK.md: by turns over size, S S S M M L (DECISIONS), in a size bug > behaviour > feature > docs > polish; an item
placed by hand says "Pinned: …" ("Pinned: first" keeps it on top; "Placed: last" puts it at the bottom, where its 3 days still count). The runner keeps this list in that order too
(run-queue.sh groom sort, at every apply). Board-only items go live at /reload-plugins; items that change run-queue.sh go live
at the runner's next restart (bash reads a script as it runs it). Whoever builds an item says each stage as it begins,
for the dev board's Dev tools fold (its In flight): `run-queue.sh tools-flight build --item "<title start>" --branch <branch>`, then
`check`, `merge --note "<what it waits for>"`, `live`, `done`.

## Waiting for the maintainer

Nothing waits.

## Done

- **TypeScript: no new Python lands in dev/: a check lets the count of .py files only go down, a build that changes a small one ports it, and new tools items name TypeScript.** *(S · behaviour)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: groom.py goes; the queue's order, its turns and the grooming record are one TypeScript module.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: queuedir.py and queue-migrate.py go; the queue folder's commits and the move of the lists into files are TypeScript.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: queue-add.py and tools-work.py go; adding an item and the tools runner's work.md changes are TypeScript.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: the dev session's two hooks and board/progress.py go.** *(S · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: the Python tests of check.sh, setup.sh and the prompts move to node tests; check.sh's Python part runs only the kept picture tests.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: the Python tests of sessions, the tests job, bug items and the board's small parts move to node tests.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **An item the maintainer sends to the bottom is "Placed: last": it sorts after every other item, but its 3 days still count, so it never starves.** *(S · behaviour)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: the Python tests of the ship, stop, build loop and restart move to node tests.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: the Python tests of the tools runner's TypeScript move to node tests (test_toolsrunner.py, test_runnerts.py).** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: the last runner helpers go: park.py, screenguard.py, the two merge drivers and paths.py; tests-move.py, a one-off, is deleted.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: ship.py and its checks go: nextline, lookcheck, handcheck, namecheck, writingcheck and builddiff.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: side-by-side.py, neutral.py, realwords.py and swifttool.py go; the built-and-mockup picture and its real-words check are TypeScript.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: docsweep.py goes; the docs sweep's record and the items it queues are TypeScript.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: settings.py, tools-flight.py and health.py go; a runner's settings, the tools build's stage and the health check are TypeScript.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **A pin can name an item whose title has quotes in it.** *(S · bug)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: errorwatch.py goes; the errors loop reads the app's new error records in TypeScript.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: errorstore.py, cameback.py and requeued.py go; the error records and the requeued items have one TypeScript module each.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: live.py, endsession.py and follow.py go; a session's live lines, Sessions' End and the Session window are TypeScript.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: the usage gate runs on the board's own gate code; usage.py, budget.py, curve.py, pieces.py and workday.py are gone.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **TypeScript: usage.py's report and log readers go, with builds.py, buildcost.py, tenths.py and limit-alert.py.** *(M · feature)* by hand by a dev agent on 2026-10-23, in the one-go port of the dev side to TypeScript (the maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next"): every .py under dev/ ported or deleted but the 9 of specs/ts-kept.txt, devboard/check.sh readers fails on any other; board checks passed.
- **The tests job starts again on new files after its run, as the watchdog does.** *(S · bug)* f95c5a64: by hand by a dev agent on 2026-10-22, a fix of the tests runner (d58317ba): the tests job started on 2026-10-20 never took its new files, so it still queued failures in the Bugs and ran while a ticket session waited for the Mac. Restarted by hand at 12:16 too (stop-tests, start-tests). Board check passed.
- **setup.sh sets the step after each release to copy it to the personal copy.** *(S · bug)* 89a8fc7e: parked on a clash with the Rust part in setup.sh; rebased by hand on 2026-10-19 (both parts kept), test_setup passed. Not set on this Mac yet: the maintainer runs `dev/setup.sh mirror` (it copies releases to the personal account).
- **The tools runner can build its items in a cloud session; this Mac checks, merges and releases them.** *(L · feature)* 4108b978 + 7ad75a2c: built in a cloud session on 2026-10-16 (about 45 minutes), then fixed here so the cloud session starts from the github.com copy and its branch is looked for there, not on GitHub Enterprise; all five board checks passed. Off by default: the tools line of the SETTINGS card turns it on. The app's queue and bug runners have the setting but do not read it yet (specs/cloud-builds.md, Left). Board 1.50.0; live at the runners' restart.
- **The Sessions card opens, lists, ends and names every session.** *(M · feature)* d970cb73: built in a cloud session on 2026-10-16 (the cloud trial: 49 minutes, $6 of the included credit), brought to main and checked by hand by the dev session (two clashes; all five board checks passed). Board 1.49.0; the session names are live at the runners' restart.
- **The dev board names its session pr-watch-dev again; /devboard full is gone; Sessions lists your sessions.** *(S · behaviour)* eb560b06: by hand by the dev session on 2026-10-15 (the maintainer: "gotta move back to naming the session for the devboard pr-watch-dev, as it was before, in project dir and so on, the split doesn't work as well as I hoped", "devboard full doesn't do anything useful, get rid of it as well", "also 0 busy"). /devboard names its session pr-watch-dev; the status line shows there or while the board is open. The Sessions card listed none because Claude Code's disableAgentView setting turns off `claude agents --json`; it now reads Claude Code's own session records, and its title counts the runners as busy. The board finds the clone from where the session started, so a shell cd before a reload no longer loses /devboard. The board's checks pass (tests, types, plugin, readers, runner). Board 1.45.0.
- **The dev board's status line shows only where the board is wanted.** *(S · behaviour)* ae535e0d: by hand by the dev session on 2026-10-15 (the maintainer: "so about that devboard info in a terminal without a devboard, what's up with that?", then "yes, build it"). Every interactive session in the clone showed the line under the prompt. Now it shows while the board is open in the session, or in a session named pr-watch-devboard or pr-watch-dev; elsewhere it is removed. The board's checks pass (tests, types, plugin, readers, runner). Board 1.44.0.
- **The dev board's and the runner's own tests leave no process and no temp folder behind.** *(S · bug)* ca6fb7e6: built by the tools runner on 2026-10-14, parked at 01:00 only because a hand commit on main had bumped the board's version too; rebased and landed by hand on 2026-10-15 (board 1.43.1), its checks passing (tests, types, plugin, readers, runner).
- **Once a day a short docs sweep finds docs, pictures and How it works texts that no longer match the app, and queues each fix.** *(M · behaviour)* 969efaaf: built by the tools runner on 2026-10-15, parked at 01:24 only because a hand commit on main had bumped the board's version too (devboard/.claude-plugin/plugin.json); rebased and landed by hand the same night (board 1.43.0), its checks passing (tests, types, plugin, readers, runner). The pause-line item parked beside it went back to the tools inbox for a fresh build: its first build, on board 1.30, clashes with today's dayview.ts, forecast.ts and model.ts.
- **/devboard names the board's session, never the start; a second board asks to take over.** *(S · behaviour)* Built by the board's session on 2026-10-15 (the maintainer: "why is devboard running automatically in this repo?", "don't want pr-watch-devboard-2 I want a message saying that a devboard is already running, want to stop that session and restart here?", "command /devboard full doesn't do anything"). The hooks load in every session in the clone and each took the name as it started; now /devboard names it. When another live session has the name, the pane asks in place of the board: Yes stops that session (only while it still has the name) and takes the name, No closes the pane. A name given by hand stays. /devboard full did nothing because Claude Code keeps the height a pane was last resized to (~/.claude.json, pluginPanes.inlineRows: 21), which beats any size asked; the board now says so. The /progress "not added" line no longer shows at every start. 565 board tests pass. Board 1.42.0.
- **The gate's controls stay put: a fixed column, the words wrapped beside it; the box's number is an edit field; /devboard full.** *(M · feature)* 648e141f: built by a fresh agent in a worktree, checked and merged by the dev session on 2026-10-15 (the maintainer: "the controls don't move when I change value", "<editable number only> % ^v", "it takes a couple of seconds to update the chart", "I mean full terminal window, I've split ghostty"); 559 board tests pass. Escape cannot cancel an edit on the real board (Claude Code takes it); Enter, Tab, ▲▼ or leaving the box keep it. Board 1.41.0.
- **The board names its session pr-watch-devboard; the dev session keeps pr-watch-dev.** *(S · polish)* 0e563edb: by hand by the dev session on 2026-10-15. Board 1.40.2.
- **The builds' budget reads plainly: the gate in three rows, one go-on time.** *(S · polish)* 212fff9f: built by a fresh agent in a worktree, checked and merged by the dev session on 2026-10-14 (the maintainer: "this is a bit confusing", "I also don't understand this", then "yes and fold in"); 552 board tests pass. Board 1.40.1.
- **The gate gets a builds' budget mode: the runners' own sessions wait on their own even line.** *(L · feature)* d75d3345 and the three before it: built by a fresh agent in a worktree, checked and merged by the dev session on 2026-10-14 (the maintainer: "will builds still happen the whole week alongside with my work?", then "A" to mockups/usage-builds-budget); usage/builds.py counts the runners' sessions by their ids; 31 gate tests, 549 board tests pass. Board 1.40.0. Off until gate.json gets "budget".
- **The week's catch-up is not shown when it comes after the run-out.** *(S · polish)* 34041613: built by a fresh agent in a worktree, checked and merged by the dev session on 2026-10-14 (the maintainer: "maybe don't show when it catches up if it is after it runs out"); 540 board tests pass. Board 1.39.5.
- **The usage charts leave out the zig-zag where it rides the pause line.** *(S · polish)* 760ec5fb: built by a fresh agent in a worktree, checked and merged by the dev session on 2026-10-14 (the maintainer: "I don't understand why are we still rendering the zig-zag with resume off, it looks like a red line over the pause"); 539 board tests pass. Board 1.39.2.
- **The usage gate works out each wait from the week's course, not from a crossing someone saw.** *(S · bug)* b0e21c44: built by a fresh agent in a worktree, checked and merged by the dev session on 2026-10-14 (the maintainer: "don't rely on crossing over event, it can be already crossed over"); usage.py waited() replays the 15-minute course; 24 gate tests pass.
- **The Bar view says when waiting builds go on, in a row of its own.** *(S · feature)* a879b540: built by a fresh agent in a worktree, checked and merged by the dev session on 2026-10-14 (the maintainer: "yes build C", mockup dev/mockups/bar-goon); "builds wait · go on about 20:30, in about 8 h, when the green tick passes 66 %". 536 board tests pass. Board 1.39.0.
- **The Bar view shows the chart's news in words, and its bar has no gaps at the marks.** *(M · feature)* cbe9e883: built by a fresh agent in a worktree on 2026-10-14's night (the maintainer: "display some of the new info ... on the linear view", "the segment bars are weird thin, but with big space"); the cause of the parked faults: a helper named `h` hid JSX's `h` (tests/test_jsxname.py now refuses it). Checked by the dev session: types, plugin, Python tests; the board tests pass but four "every line fits" ones time out at 30 s under load 250 (pass with 180 s). Board 1.38.0.
- **While builds wait, the usage charts show where and when they go on.** *(M · feature)* 6829d5ed: the same agent (the maintainer: "a thin green line from the usage line dot to the resume line? and a time estimate"); "builds go on about Thu 07:50, in about 18 h". Board 1.37.0.
- **The resume switch picks the mode, the Day view says when builds pause and go on, and the catch-up line is thin grey.** *(M · feature)* 1320667e: built by hand by the dev session on 2026-10-14 (the maintainer: "disable that fit check when resume is on", "relevant details about time ... in day view", "or keep it gray"; each "yes"). Board 1.35.0.
- **The resume line has its own switch and a box for its gap, and the zig-zag's row says how long builds run and wait.** *(S · feature)* f04249e8: built by hand by the dev session on 2026-10-14 (the maintainer: "I'd rather make it a toggle", "like 5% instead of 35%", "yes build it like you've shown above"). Board 1.34.0.
- **The week runs out where a zig-zag at this week's usual pace reaches 100 %, in the week and the Day view.** *(M · feature)* c399dbd7: built by hand by the dev session on 2026-10-14 (the maintainer: the zig-zag, "the highest usage rate of change", then "yes" to the median of the 15-minute steps with use; week A, day B); hooks/zigzag.ts, dayview.ts, weekmarks.ts, usage.py --series every 15 minutes; tests first in zigzag.test.ts. Board 1.33.0.
- **After a wait at the usage gate, builds go on only under a resume line 5 points lower, set on the board.** *(M · feature)* f2cee709: built by hand by the dev session on 2026-10-14 (the maintainer: "the unpause line … configurable as well with a gate", then "5"); usage.py --gate and state/gate-held.json, the board's gate.ts, gatebox.tsx (bare), Usage.tsx, weekchart.ts; tests first in test_usagegate.py. Board 1.32.0.
- **The week's chart shows where the week runs out at the gate and when the calendar catches up, each time on its line.** *(M · feature)* 6697e138: built by hand by the dev session on 2026-10-14 (the maintainer: "lgtm" to mockups/usage-lines, then the red line thin and dashed as the Day view's); hooks/weekmarks.ts, its tests in tests/weekmarks.test.ts. The days start at midnight. Board 1.31.0.
- **Pause here on hover over a queue's number: the amber ‖ and the line it would make; a click places it, a second takes it away.** *(S · bug)* 9caed7de: built by hand by the dev session on 2026-10-14; queuehit.tsx, its hover and clicks tested through the kit's pointer events. Board 1.29.1.
- **Pause here: a dim ‖ on every queue's row, the pause line it makes shown under the pointer, its runner pausing before that item.** *(M · feature)* 7edaba64: built by hand by the dev session on 2026-10-13 (the maintainer: "ok"); runner/ts/pauseat.ts and the board's QueueList, tests first. The hover preview is the surface's (plugin tests cannot see hover): check it in a real terminal. Board 1.29.0.
- **Every change on main is on the Released card with a notification: a board by its version, the rest Tools.** *(M · feature)* b609e53b: built by hand by the dev session on 2026-10-13 (the maintainer: "ok"); reader/boardreleases.ts, its test first. Board 1.28.0.
- **A runner session opens live in a Ghostty window: Session on its In flight card, or a click on its name in Sessions, lit under the pointer.** *(M · feature)*
  Built by hand by the dev session on 2026-10-13 (the maintainer: "a [ Session ] button for inflight that opens a
  terminal window that I can watch", "or at least let me click the session in sessions card ... I need visual
  feedback on hover", then "yes" to both). runner/follow.py follows the session's transcript (found from its pid):
  its words, each tool in one line, an edit with its change, each result cut after 6 lines; its thinking only when
  the transcript keeps it (Claude Code mostly saves it empty). The name is a plain Button (Line's `link`), so the
  pointer lights it. Tests written first: test_follow.py and pane.test.ts. Board 1.27.0.
- **After a press, the dev board never shows the old state again for a moment: a read that began before the press is dropped.** *(S · bug)*
  Built by hand by the dev session on 2026-10-13 (the maintainer: "yes"; the tools runner paused for the move):
  every press that changes the board (Pause, Resume, Stop, Start, a setting, the gate's box, a clear) bumps
  board.changes; a read whose count moved while it ran drops its result and reads once more; End and a clear ask
  for a fresh read. The cause of the gate's ▲▼ going back: a read that began after one write landed and ended
  after the next said the older number for a read's length (5 s, usage.py runs again after gate.json changes).
  Tests written first, seen failing: the gate box and Resume under a 3 s read. Board 1.26.8, every check passes.
- **Builders write each test first, run it alone, and see it fail, then pass: no test ships never run.** *(S · behaviour)*
  Built by hand by the dev session on 2026-10-13 while the tools runner was paused for the move (the maintainer:
  "yeah I thought we go TDD"): runner/ts/buildloop.ts's note is TEST FIRST (single-test run, red then green, no
  full suite or whole module), with the move-out exception; its test written first and seen failing; runner tests
  324 of 324 pass.

Built on branch tools-batch1, merged into the live folder by the maintainer.

- **The dev board's versions, commits, specs and errors open on ⌘Click.** *(S · feature)* 3fa123a: built by the tools
  runner (c979c1e), parked at 00:46 for a clash on plugin.json's version with the hand-merged reviewer-stop fix;
  rebased by hand on 2026-10-10 (1.17.0 kept), every board check passes. Its note asks the maintainer to ⌘Click a
  link in Ghostty and in IntelliJ.
- **A build that ends while its reviewer runs goes on, and the next build starts clean.** *(S · bug)* 56a7559: built
  by the tools runner (2dc13ac), parked at 00:11 for a clash with the gate fix in runner/ts/tests/buildloop.test.mjs;
  rebased by hand on 2026-10-10 (one conflict: the test world's arguments, both kept), runner, tests and types pass.
- **Tools card and Tools in flight on the dev board.** *(M · feature)* 624218d: Tools beside Next up and Bugs (work.md's
  queue, the item being built first), Tools in flight at the bottom (Build, Check, Merge, Live; Merge and Live held
  while they wait for you), from state/tools-flight.json, written with runner/tools-flight.py.
- **The type check runs with the board's checks.** *(S · behaviour)* f9fb3f3: devboard/check.sh runs the board's tests,
  the type check (tsc -p devboard --noEmit), the plugin check and the readers' tests; tsc goes to TypeScript's latest
  release once a day when online, before the checks; a failed type check names its TypeScript version.
- **Queue, not Next up.** *(S · polish)* 40773f0: The Queue, Bugs and Tools cards: titled with their counts ("1 building
  · 29 waiting"), the item being built first (a spinner, its title in blue, "building"), the rest numbered from 1.
- **A green pulsing border on the In flight cards that are working.** *(S · polish)* 7c8b197: The In flight cards (the
  runner's, the bug runner's, the tools') pulse green while their runner works (a Claude session of its own or a stage
  running), steady green with reduced motion, calm while waiting, grey while restarting, red only when stopped
  (devboard/hooks/working.ts).
- **Queue grooming by itself.** *(M · behaviour)* 139ec91: runner/groom.py is the one order of every list ("Pinned:
  first" on top, then size, kind, move-outs last); the runner sorts its list at every apply (each move in queue.log),
  the tools' work.md too, and queue-add.py places by it; a weekly groom session drops what it proves shipped or
  duplicated and asks about the rest (Waiting on the side). Live at the next runner restart.
- **The suite log in its own pane.** *(M · feature)* 686ff0a: Log on a failed Tests job card opens a focused pane "Suite
  log · vX.Y.Z" (Escape or Close closes it): what failed first, each failed test or check with its first error lines,
  then the whole log, scrollable (board/suitelog.py).
- **The runners' session settings: model, effort, workflows.** *(M · feature)* 166a26f: A line each under the board's
  top for the runner's and the bug runner's sessions: model (Claude Code's own list), effort (low to max), workflows,
  each a button; state/sessions.json, read by session() as each session starts (--model, --effort; workflows on: the
  build's review as one workflow); Watch and the queue.log line say what a session runs on. Live at the next runner
  restart.
- **Watch as its own card across the full width; columns end at their own height.** *(M · polish)* 5d8f3ed: Watch is a
  card of its own: wide, under the two top columns across the full width (both open: side by side); narrow, under its In
  flight card; the top columns end at their own height, no card stretches.
- **Model and effort are dropdowns; effort has its default, named.** *(M · feature)* 4d90d8f: The runner lines'
  model and effort are Claude Code's own Select, in the line (a click opens it, ↑ ↓ Enter pick); effort gains
  "default", no --effort, named from the session's init event ("default (xhigh)"), before any from Claude Code's
  settings.
- **A tools runner builds this queue by itself.** *(L · behaviour)* 0b969bd, a3c8849: tmux pr-watch-tools-runner
  (runner/tools-runner.sh, LANE=tools) builds work.md's first item in ../pr-watch-work/tools on a
  tools/<slug> branch, checks it itself (devboard/check.sh), one fix session, rebases on a main that moved, merges
  fast-forward, writes the Done line, restarts the runners when runner files changed; parks under "Waiting for the
  maintainer". runner/common.sh holds what the runners share. The board: "tools runner" on the states line, its own
  settings line, "built by the tools runner", "devboard updated to <v>" once after it reloads itself. Built by hand,
  the last one so.
- **The board names its session pr-watch-dev when it starts.** *(S · feature)* 3e15468: A second after an interactive
  session starts in the pr-watch clone or pr-watch-tools, the dev board runs /rename pr-watch-dev, so messages from
  other sessions find it by name (devboard 1.7.0, hooks/sessionname.ts). It reads Claude Code's own session records
  (~/.claude/sessions), counts only sessions whose process still runs, and takes the first free name: a second session
  there becomes pr-watch-dev-2, a third pr-watch-dev-3. A session already named so (a reload, a resume) or named by hand
  keeps its name. The maintainer sees "Session renamed to: pr-watch-dev" in the transcript; the board reloads by itself,
  and the reload names the sessions open now, except one named by hand. Tests cover the free name, the kept names, a
  crashed session's record, a service repo and a claude -p session; the slow toasts test now has 10 s.
- **No Close button: the pane's own ✕ closes it.** *(S · polish)* c68a072: The dev board's top line has no Close button
  any more, only Pause or Resume (the maintainer, 2026-10-07: "there's already an x there, why do we need close"); the
  pane's own ✕ or Escape closes it. The close hook now does what Close did: the 5 s reads and the motion stop, and no
  list is selected when the board opens again; with a list selected, the first ✕ or Escape lets it go. That choice is
  one plain function, closes() in hooks/state.ts, with its own test; the pane tests close the board through a small test
  plugin, since a test cannot press the ✕. The Suite log pane keeps its Close for now. Devboard 1.7.1; the board reloads
  by itself.
- **queue-add refuses what queue-insert cannot read; a failed insert is never silent.** *(S · bug)* 9019c46:
  queue-add.py now refuses an item file the runner's apply cannot read (a number before its bold title, no bold title
  first, no closing **) and says why; queue-insert.py and queue-remove.py say why in one plain line instead of a
  traceback. The runner applies its inbox with the new runner/inbox-apply.py (shared insert and remove in
  runner/queuefile.py): a file not applied moves to inbox/done/<name>.failed and leaves one queue.log line (" not
  queued: 18-card-top.item: <why>", " not dropped: ..."), one bad file never blocks the rest, and a removal and an item
  written within 10 minutes of each other go both or neither, so a failed rewrite no longer drops the item it replaced.
  The dev board (1.7.2) shows each such line of the last day as a red toast and notification, and /progress lists them.
  The board reloads by itself; the runners' apply is live at the runners' restart.
- **Stop and Start: a clean end of everything, beside Pause.** *(M · behaviour)* d6559c4: The dev board's top line is
  now [ Pause ] [ Stop ]. Stop asks "Stop now", "After the current items" or "Cancel" and runs run-queue.sh stop-all
  now|after (runner/stop.sh), which writes state/STOPPED and ends everything from its own tmux session, pr-watch-stop.
  Stop now: no Claude session and no push starts any more; a push or release under way, or a tools merge with its Done
  line, finishes first; then every loop ends (the three runners, the tests job and its suite, the errors loop, the
  health loop, the watchdog), and every runner session with it, not kept for a resume. After the current items: each
  loop finishes its item and ends by itself, then the same. The inbox items a killed build had taken are pushed, and
  what a build left uncommitted goes on a branch stopped/<folder>-<time>, so the next build starts clean. You see an
  amber "Stopped by you at HH:MM" card (never red, no toast, no Stuck row) and [ Start ], which runs run-queue.sh start:
  the stop ends, a Pause with it, and everything starts again; interrupted items build again from scratch. While it
  stops, the card says what it waits for, and the top line shows Pause, Stop and Start. Only a "claude -p" whose pid a
  runner wrote is ended: your own sessions are never touched. Devboard 1.8.0 (the board reloads by itself); the runner
  side is live at the runners' restart.
- **The board reads the runner's state in TypeScript; /progress becomes a board command.** *(L · feature)* 81df840: The
  dev board no longer runs board/progress.py every 5 s: the readers moved into the board as TypeScript,
  devboard/hooks/reader/ (a file per part: the runners' lines and processes, the item in flight, the lists, releases,
  usage, sessions and their cost, the tests job, the tools, the stop, the errors, Stuck, which "default", the suite
  log), typed by hooks/model.ts and read in the session through one Io made from $ (ps, git, tmux, lsof and tail as
  before; usage.py, still Python, at most once a minute; long transcripts read on from where the last read stopped; a
  queue.log past 4 MiB read from its end; caches written whole). You see the same board; a read of a copy of the live
  state gave the same JSON and the same /progress lines as the old progress.py. /progress is now a board command: those
  lines in the transcript with no Claude turn (--peek, --all, --since as before); where the board does not run,
  /progress goes on to the progress skill. board/progress.py is a few lines that hand the skill's call to
  devboard/progress.mjs, the same read by node; the other board/*.py files are gone, their tests ported to
  devboard/tests/reader-*.test.ts on a made-up world. failed-tests.py's and errorstore.py's reading now has a TypeScript
  twin in the board (noted on both sides) until the runner is TypeScript. Devboard 1.9.0: the board reloads by itself;
  the runners never used board/, so their restart after the merge changes nothing. What waits: the progress skill
  (pr-watch's .claude/skills/progress) can say "type /progress" instead of calling board/progress.py, whenever you want.
- **The runner in TypeScript, in steps.** *(XL · behaviour)* d873d18: Step 1 of 8: the runner has a home for its
  TypeScript. runner/ts/ holds the parts (a pure .ts file each, run by node with no build step, through
  runner/ts/cli.mjs), and run-queue.sh calls them with ts (runner/ts.sh). ts uses the first node that can run .ts files
  (22.18 or newer): on PATH, else Homebrew's, else nvm's newest. board/progress.py now finds node the same way. When
  there is no such node, or a part fails, ts writes one queue.log line and does not repeat it while the problem stays
  the same. The first part moved: the tests job's tests-job.json, which an embedded Python script used to write, is now
  written by runner/ts/testsjob.ts. A side-by-side run gave the same file. Its fields are described once, in
  devboard/hooks/statefiles.ts, and the board's reader reads the file with the same types. You see the same board.
  devboard/check.sh runs a fifth check, runner: node's own tests for runner/ts/ (the plugin's tests cannot import from
  outside devboard/). The other seven steps are in specs/runner-typescript.md and are queued in work.md as steps 2 to 8,
  pinned in order. Devboard 1.9.1 (the board reloads by itself); the runner side goes live when the runners restart.
- **The runner in TypeScript, step 2: the tests job's bug items.** *(M · behaviour)* 72e24ea: queue_bugs and
  queue_flakes moved to TypeScript: runner/ts/bugitems.ts decides, runner/ts/world.mjs reads and writes (WORK.md and the
  inbox, queue-add.py, queue.log, tests-job.json, flaky.log), and run-queue.sh calls ts queue-bugs and ts queue-flakes;
  ts now hands each part the runner's folders (T, S, LOG, TAG, DEV, REPO). The failed tests are read the board's way
  (reader/failedtests.ts, new failedLines: the lines failed-tests.py prints; a name with a letter outside ASCII now
  reads too). The old bash and the new part, run side by side on the same log, gave the same items, queue.log, flaky.log
  and tests-job.json. Two small changes: a title wrapped onto two lines in WORK.md counts as queued, and a test is
  marked queued only when queue-add.py took it; the board no longer counts a refused item as queued.
  runner/failed-tests.py stays for named, suite and ship's park (steps 3 and 6). You see the same board. Devboard 1.9.2
  (the board reloads by itself); the runner side is live at the runners' restart.
- **The runner in TypeScript, step 3: the tests job.** *(M · behaviour)* d5bc950: The tests job now runs in node:
  run-queue.sh's tests_job calls ts tests-job, which runs until Stop. runner/ts/testsloop.ts picks each new release tag,
  runner/ts/suite.ts runs the full suite and reruns the failed tests alone, and runner/ts/testsworld.mjs does git,
  tests/run.sh, the clocks and the switches. slept still asks Python's two clocks, because node's own clocks count sleep
  too. The old bash and the new part, run side by side on the same fake releases, gave the same queue.log, items,
  flaky.log and tests/run.sh calls, so you see the same board. A few small changes: tests/run.sh no longer gets the
  runner's folders; when node fails or is missing, that is said once and tried again every 2 min; a tag is marked tested
  as soon as its suite ends, so a later step that fails never runs the suite again; a release that cannot be checked out
  is said in queue.log and counts as failed (the bash ended the job there). The suite's unused quick mode is gone, with
  runner/quick-modules.py. runner/failed-tests.py stays for ship's park (step 6). The board's newest-tag reading is now
  one shared function. Devboard 1.9.3 (the board reloads by itself); the runner side is live at the runners' restart.
- **The runner in TypeScript, step 4: one Claude session and its waits.** *(L · behaviour)* afac90b: runner/common.sh's
  session, ready, limited, offline, nap and hold now run in node: runner/ts/session.ts runs one claude -p session (the
  lane's model, effort and workflows, the resume after a network drop or a Pause, at most 6 times, its queue.log lines),
  runner/ts/waits.ts waits for Pause, Stop now and the health check and naps, runner/ts/hold.ts takes the ship and land
  locks; the real reads and writes are in sessionworld.mjs, waitsworld.mjs and lockworld.mjs. The bash keeps the names:
  session still sets RESULT and LAST_OUT, and now CUT, which limited and offline read. claude and live.py still run side
  by side with claude's pid in <answer>.pid, so Pause, Stop and the board's Watch find a session as before, and
  live.py's errors still show on the tmux pane; the tests job's nap is the same nap. No node before a session, a ready
  or a hold is said once and tried again every 2 min (a session that started is never run again; a ready whose STOP came
  ends); nap then waits the same way in bash. ts now says each part's trouble once until that part runs well, so a nap
  between two failed tries no longer says it again; common.sh sources ts.sh, so the tools runner has ts too. You see the
  same board and the same queue.log lines; stopping_now stays in bash for stop.sh until step 8. Live at the runners'
  restart.
- **The runner in TypeScript, step 5: the errors loop and the groom session.** *(M · behaviour)* b964112: The errors
  loop and the weekly groom session now run in node: run-queue.sh's errors_loop calls ts errors-loop
  (runner/ts/errorsloop.ts, with errorwatch.py and the session in runner/ts/errorsworld.mjs) and groom_week calls ts
  groom-week (runner/ts/groom.ts, with state/.groomed, groom.py and the work.md commit in runner/ts/groomworld.mjs);
  both run their triage or groom session in node itself. The prompts are the bash ones word for word, and the queue.log
  lines, Stop, Pause, the health check, the records given back and settled are as before, so you see the same board and
  the same "errors: " and "groom: " lines. A few small changes: the groom now waits 7 full days between runs (the bash's
  find let it run after 6); runner/groom.py is executable, as the groom prompt runs it directly; the tests job and the
  errors loop share one bash loop (until_stop) and one wait for Stop; a node that fails or is missing is said once, the
  errors loop tries again every 2 min and gets back what it was triaging, the groom tries again at the runner's next
  pass. A change to runner/ts/ reaches the errors loop and the tests job at their next Stop and Start, not at restart
  (step 8). Live at the runners' restart.
- **The runner in TypeScript, step 6: shipping.** *(L · behaviour)* e54d9d2: The shipping runs in node now: the parse
  check, the fix session, park, the push with its replay over a main that moved, the release, the fix folder and the
  rebase session (ts ship, park, push, replay and fix-tree; runner/ts/ship.ts, syntax.ts, push.ts, release.ts,
  rebase.ts, park.ts, the real git and files in shipworld.mjs). Each answers in a file that run-queue.sh reads; the
  retry when node fails is common.sh's answered, shared with session, and a wrong call is no longer tried again. A
  session that started is never run twice: a ship stops for the doctor, the loop's replay parks the next item. The ship
  lock now holds node's own pid, so a node that dies lets go. The loop's move onto a fixed item uses the same replay, so
  the merge drivers are named once. A park now names the files that do not parse, and park.py works again (since 12c8ffa
  every park failed on a missing title). runner/failed-tests.py is gone. The fix and park folders are checked out by
  force. The maintainer sees the same queue.log lines, except "the check again in 30 min" and "log" where they said "the
  suite". Live at the runners' restart; the board reloads by itself (devboard 1.9.4, a comment only).
- **The runner in TypeScript, step 7: the build loops.** *(L · behaviour)* dab3d58: The feature and bug runners' loop
  and the tools runner now run in node: run-queue.sh's loop calls ts build-loop (runner/ts/buildloop.ts; the inbox, the
  first item and the save in runner/ts/inbox.ts; git, the Python and the sessions in runner/ts/buildworld.mjs), and
  runner/tools-runner.sh is a few lines that call ts tools-loop (runner/ts/toolsloop.ts; the check, the merge and the
  park in runner/ts/toolsland.ts; the real world in runner/ts/toolsworld.mjs). What both loops do alike at each pass is
  runner/ts/pass.ts, and common.sh's run_loop runs each. The prompts and the queue.log lines are the bash ones, word for
  word, so you see the same board. The item being shipped ships beside the next build in a node of its own, as bash's (
  ship ) &. Node failing before a loop begins is said once and tried again every 2 min (its STOP ends that wait); after
  it began, the loop waits for the item being shipped, keeps the queue change, and the runner stops, said ("stopping:
  the loop failed in node"), so a half-built item never builds twice. A few small changes: the queue change a pass took
  (the inbox, the order) is no longer lost after a usage-limit or network retry, a Stop while paused, or an empty queue;
  the feature runner no longer clears the bug runner's .bugs-idle; a WORK.md title wrapped onto two lines or with a * in
  it reads whole; the 30 s between items is a nap that STOP ends; ts hands each part its STOP file; the board's reader
  and statefiles.ts count as runner files for the tools runner's restart. common.sh's ready, hold, let_go and quiet_git
  and run-queue.sh's replay and first_item, which nothing called any more, are gone. Live at the runners' restart.
- **The runner in TypeScript, step 8: the watchdog, Stop and Start, the commands.** *(L · behaviour)* 9259d9c: The last
  of the runner's bash moved to node: run-queue.sh and runner/tools-runner.sh are now a few lines that hand their
  arguments to runner/ts/cli.mjs (runner/ts.sh's run_node; bash stays node's parent, so the board still finds
  run-queue.sh <command> in ps), and runner/common.sh and runner/stop.sh are gone. run-queue.sh's commands are
  runner/ts/commands.mjs: start, stop, pause, resume, status and the loops turned off (control.ts), the restart
  (restart.ts), Stop and Start (stop.ts), the watchdog with its doctor and its look at the tools runner (watchdog.ts),
  the fix session by hand (fix.ts); the parts alone stay for a hand run (parts.mjs, now with tools-watch). The runner
  finds its folders itself, from where it is, $HOME and the lane. You see the same board, the same tmux sessions and the
  same queue.log lines, word for word; the doctor's prompt now says the commands run in node. A few small changes: with
  no node a command says so in queue.log and does not run (the bash's 2 min retries are gone: node runs the whole
  runner); node failing says its error in one line, a loop's as "stopping: the loop failed in node (<error>)" so the
  watchdog's doctor looks, also when it does not load. Live at the runners' restart; the tests job and the errors loop
  take the new code at the next Stop and Start; the board reloads by itself (devboard 1.9.5, comments only).
- **The usage gate keeps the week on pace: a build waits while the week is ahead of the calendar.** *(M · behaviour)*
  4fa9e78: usage/usage.py --gate now lets a build start only while the week used is at or under the pace line plus
  gate.json's points (0 by default), never pauses in the last 12 h before the weekly reset, and drops the old "no pause
  from 100 - points %" rule, so a high week mid-week still waits. A refill (the week's % falls to under half with the
  same reset time) is kept in state/usage-refill.json and the pace line starts again from it; the estimates and the
  calibration count from it too. The pause's words, usage.py's line, /progress and the board's Gate row say "on pace" or
  "2 % ahead · on pace again about Thu 14:20", and "no pause from Sun 20:00"; the week's bar loses its off stretch and
  is red only while builds wait. The gate is live once merged (the runners call usage.py at each build); the board
  reloads by itself (devboard 1.10.0). It waits for the maintainer to turn the gate on in the Gate box (it is off in
  gate.json), its points at 0 for the plain pace line.
- **The groom runs once a day, not once a week.** *(S · behaviour)* ccb6395: The feature runner's groom session now runs
  once a day: 24 h between two sessions, not 7 days (runner/ts/groom.ts: DAY, groomDay; the hand part is now `node
  runner/ts/cli.mjs groom-day`, its test devboard/tests/test_groomday.py). Every word that said weekly now says daily:
  the session's task ("Once a day the pr-watch queue runner grooms its lists"), its queue.log line ("groom: the daily
  look for what shipped or is there twice"), its work.md commit ("work.md: the daily groom dropped what shipped or was
  there twice"), groom.py's help, the board's Waiting on the side ("no daily look yet"), the End question ("The daily
  groom ends; what it dropped stays, the rest waits for tomorrow.") and /progress ("The daily groom asks you about: …");
  README.md and specs follow. Tests: a groom 23 h ago does not run again, one 25 h ago does, in node and through the
  real part; the /progress groom line has its own test. Board 1.10.1. The new 24 h is live at the runners' restart; the
  board reloads by itself.
- **A rebase never stops a runner: no test runs in it, and a park finds its item by the title it started with.** *(S ·
  bug)* 6145a48: The rebase session now checks only that the files it resolved parse and runs no tests (the tests job
  tests each release), and it names the bug runner's own fix folder. A park looks the item up by the title its build
  started with (the "start:" line), then by the build's subject; when the runner parks a build and finds its item
  neither way, it parks it under that title in Waiting for the maintainer, nothing leaves the queue, and the runner goes
  on. A park by hand with no title still fails when nothing matches. Not changed: a clash found at the push itself still
  stops the runner (rebase by hand). Live at the runners' restart.
- **A runner session never puts anything on the maintainer's screen.** *(S · bug)* 6756a8a: Every runner session (build,
  fix, rebase, triage, doctor, groom) now gets one rule after its task (runner/ts/screen.ts): no window, no app, no
  open, no osascript that shows anything, no NSApplication or NSWindow; pictures and page checks only through PR Watch's
  tests/browser.py or pictures/shoot.py (mock.py and panel-states.py only with --no-open); a check that needs another
  engine becomes a note for the maintainer; temporary files never in /tmp. A guard, runner/screenguard.py, given to each
  session as a PreToolUse hook with --settings, refuses a Bash or Monitor command that names NSWindow or NSApplication,
  or runs open or osascript, and tells the session what to do instead; tests/browser.py, "--state open", commit messages
  and PR Watch's fake osascript file go through. The maintainer sees nothing new; a session's window simply no longer
  appears. Not caught by the guard: a Swift file written with the Write tool and then compiled (the rule still forbids
  it). Live at the runners' restart.
- **The groom's questions leave once their item is gone.** *(S · bug)* 7a9b07f: The dev board's Groom row and /progress
  now show a groom question only while its item is still in a list: the Queue, the Bugs, Waiting, the inboxes, the
  tools' queue or its Waiting (devboard/hooks/reader/asks.ts, used by reader/queue.ts). A question about an item dropped
  by hand, like inbox/bugs 11 and 15 on 2026-10-07, is not shown; with none left the row says what the groom dropped and
  when. Items are found by their bold title, with or without their tag right after it, as the groom finds them. When
  WORK.md or work.md cannot be read, every question stays. The next groom still starts state/groom.json afresh (now
  tested). Board 1.10.2; the board reloads by itself. Seen while building: the board's Queue and Bugs cards list only
  items tagged right after their title, so 7 of today's 11 Bugs are missing there; a separate fix.
- **Queue changes from the inbox reach main at once, never only in a build's base.** *(S · bug)* c1bf447: Each pass's
  queue change (the inbox's new items and removals, the list's order) is now pushed to main alone before its build
  starts, under the ship lock and replayed over main when main moved, so a build that fails, parks or is cut by the
  usage limit takes no queue change with it. inbox-apply.py leaves the files it applied in the inbox; the runner moves
  them to inbox/done only once the change is on main (one that queue-add.py moved down a place meanwhile is found by the
  rest of its name), and a push that cannot happen stops the runner with the files kept. When an item is being shipped,
  the pass first waits for that ship to end (its push and release, about a minute; longer if its parse check needs a fix
  session), because the change replayed over a main without that item clashes on WORK.md's renumbered list: a pass with
  a queue change no longer builds beside the ship before it. queue.log says " pushed the queue change to main: <sha>".
  Live at the runners' restart.
- **/progress is laid out in named sections, one line per thing.** *(S · polish)* 021c66a: /progress now answers in the
  look the maintainer accepted (specs/progress-format.txt): the header with the time; "Released today: N (first to
  last)" with the last three in columns, newest first; Running now, a row each for Build, Tests, Tools and Bugs (a stop
  or a pause first), the label in a fixed column and a second indented line only when needed; Needs your answer,
  numbered: the groom's asks ("Drop bug "…"? Fixed in 37281a8.") and every parked item of WORK.md and work.md with its
  own question; Usage in one line, the gate on a second when both do not fit in 100 columns. A section with nothing in
  it is left out, and titles are cut with "…". Released now counts today's releases (--since and --all count from their
  time); the board still marks as new what came since the last look. progress.py prints the same through progress.mjs.
  Board 1.11.0: the board reloads by itself, no runner restart needed. Waits: the progress skill's SKILL.md in pr-watch
  (local, not in git) still looks for "the runner is NOT running", which /progress no longer says; it should look for
  "stopped since" or "not running".
- **The dev board's words follow the writing standard.** *(M · polish)* a49061b: Every text the dev board draws or
  prints now follows specs/writing-std.md: a stopped or stopping runner says what to do ("Start it again with
  run-queue.sh start.", "Press Start to go on."), one wording for starting a runner on the cards, the status line and
  /progress, active lines ("The usage gate pauses builds"), no arrow joining ideas, no stale progress.py on the cards
  ("Not read yet."), and board/progress.py's no-node error says how to fix it. No line got longer where the board would
  cut it. A new test (devboard/tests/writing.test.ts, tests/sentences.ts) runs the standard's sentence check, no
  sentence over 25 words, on everything the board draws in every test state (60 to 1000 columns), its toasts, status
  line, questions and /progress. The board reloads by itself (devboard 1.11.1); nothing waits for the runners' restart.
  Before → after: - Runner stopped banner: "Nothing builds until run-queue.sh start." → "Start it again with
  run-queue.sh start." - Stopping banner: "Nothing new starts until run-queue.sh start." (cut at 80 columns) → "Then
  start it with run-queue.sh start." - Gate banner: "Builds are paused by the usage gate until about …" → "The usage
  gate pauses builds until about …" - Stopped by you banner: "Nothing runs until Start." → "Press Start to go on." - Bug
  runner and Tests job cards with nothing read: "progress.py says nothing of it yet" → "Not read yet." - Bug runner
  stopped: "run-queue.sh start starts it again." → "Start it again with run-queue.sh start." - Tests job not running:
  "run-queue.sh start starts it." → "Start it with run-queue.sh start." - Bug runner waiting: "No bug in its list. It
  looks at main every 5 min." → "No bug queued. It looks at main every 5 min." - Tests job failed: "1 failed → 1 bug
  item queued" → "1 failed · 1 bug item queued" - Usage with no numbers: "usage.py gave nothing" → "usage.py gave no
  numbers yet." - Session settings: "bug runner its builds, fixes, rebases run on" → "bug runner builds, fixes, rebases
  run on"; "tools runner work.md: its builds, fixes run on" → "tools runner builds, fixes run on" - Read error: "could
  not read the runners' state: …" → "Could not read the runners' state: …" - Toast: "Tests failed on v1.72.3: test_x → 1
  bug item queued" → "Tests failed on v1.72.3: test_x · 1 bug item queued" - Stop question: "Stop everything the dev
  flow runs? Stop now: every runner session ends; a push or release under way finishes first. After the current items:
  each loop finishes its item first. Your own sessions stay." → "Stop everything the development flow runs? Stop now:
  every runner session ends, but a push or release under way finishes first. After the current items: everything that
  runs finishes its item first. Your own sessions stay." - Status line: "■ stopped by you at 18:03 · Start starts it all
  again" → "■ stopped by you at 18:03 · press Start to go on" - /progress: "(run-queue.sh start starts it)" → "(start it
  with run-queue.sh start)" (Build, Tests, Bugs, the watchdog); "Start (run-queue.sh start) starts it all again; …" →
  "press Start (or run-queue.sh start) to go on; …"; "/progress --since takes a time as 2026-10-07T08:00; nothing read."
  → "Nothing read. Give --since a time like 2026-10-07T08:00."; its description "How the runners do, in plain lines:
  released, shipped, built, tests, usage" → "How the runners do: released, running now, what needs your answer, usage" -
  board/progress.py: "progress.py: no node that runs TypeScript (22.18 or newer); the read runs in node now
  (devboard/progress.mjs)" → "progress.py: no node 22.18 or newer found. Install one (brew install node), then run
  progress.py again." Kept as they are: the queue.log lines the board shows (other scripts read them word for word); "No
  Claude session starts until Resume." and "Goes on when the health check is green." (more words would be cut at 80
  columns); /progress's "in its list" (its approved layout); the card titles in capitals (a look, not words); "workflows
  off" (a switch shows its state, as the gate's [on] does); the "Could not …" toasts (their error says what failed).
- **Release notes are written to the writing-std skill.** *(S · docs)* 4ba7c87: Build sessions now write each CHANGELOG
  section to the writing-std skill of the build they ship (runner/prompt.md step 5): the first bullet says what changes
  for the user, or "Nothing changes for you" for a test-only or internal fix, with commands, settings, files and
  versions exact, in backticks. ship.py runs the build's own skills/writing-std/check.py on the section
  (runner/writingcheck.py) and refuses it while a sentence is over 25 words, writing nothing and naming the line; an
  untagged bullet is still refused, both named at once; a missing or crashing check.py is refused and named as such;
  past sections are not checked. Live at the next build session after the merge (prompt.md and ship.py are read at each
  build, no restart). What waits: the pr-watch-dev session adds one line to the note at the top of PR Watch's
  CHANGELOG.md, each entry is written to the writing-std skill.
- **The watchdog fixes whatever goes wrong in any lane by itself, and the In flight card shows it.** *(M · bug)*
  710f382: The watchdog now watches every lane (the runner, the bug runner, the tools runner, the tests job, the errors
  loop, the health loop) and gives each kind of trouble one doctor session, at most 3 in 12 h a lane, no usage gate: a
  stop that is not yours, then the runner starts again; a release that failed, fixed and cut again (run-queue.sh
  release, in its own tmux session); a stage or session stuck past three times its usual time (at least 10 min, its lane
  quiet; a push waiting for GitHub or its turn at the ship lock, or a session while paused, is not stuck), where the
  doctor ends the hung process or the lane restarts with its ship shipped first; a lane gone with no word starts again.
  Each step is one queue.log line, "watchdog: <lane> <what went wrong>: <what the doctor did>", and the doctor fixes the
  cause where it lies (a bug item for PR Watch, a tools item in work.md). Every runner session's prompt now opens with
  runner/charter.md. On the dev board a ship with no line yet shows its own Check running, never the last ship's red
  Release; a stuck stage is amber ("stuck 3 h 52 min (usually under 1 min) · the watchdog is on it"), its card's edge
  too, then "Unstuck at 02:31 (Check ran 4 h)" for an hour; red stays for a runner that stopped. Spec:
  specs/watchdog.md. The board reloads by itself; the watchdog goes live at once at run-queue.sh restart and from then
  on restarts itself when its code changes; the runners' sessions get the charter at the runners' restart.
- **The check that changed files still parse can never stall a runner.** *(S · bug)* 0170ae3: The parse check before a
  ship now writes each changed script to a temp file and parses that file, with nothing piped between node and the
  parser, and kills a parser still running after 60 s. Its git reads of the changed files stop after 60 s too. A file
  that timed out is checked once more; a second timeout stops the ship with "the parse check timed out on <file>" in
  queue.log and no fix session, so the watchdog's doctor looks. A real syntax error goes on as before. Tests: a parser
  and a git read that sleep past the timeout, the check and the ship on a second timeout, a 700 KB Python file and shell
  script that parse. Live at the runners' restart.
- **A build that changes the look matches its accepted mockup before it commits.** *(S · behaviour)* c5897c4: A pr-watch
  build whose item names a mockup or an accepted picture now copies that mockup's CSS values. It uses a theme token only
  where the value is the same. Before it commits, it shoots the built part at the mockup's width. It puts that shot next
  to the mockup in one picture, with pictures/side-by-side.py (headless, no window). It fixes every difference it sees,
  and the picture goes into the commit, in pr-watch's tests/looks/. The review gets the shot, the mockup and that
  picture, and fails any difference. ship.py refuses such an item while the build has no new picture there
  (runner/lookcheck.py). mock.py and side-by-side.py now share one headless Chrome (pictures/chrome.py). You see a
  side-by-side picture in each look item's commit. Live at the next build session after the merge: prompt.md and ship.py
  are read as each session starts.
- **A change to work.md, specs or notes on the tools' main does not restart a build's check.** *(S · behaviour)*
  83e85ee: When main moves after a tools item passed the runner's own check, the runner rebases on it as before, then
  looks at what changed since the check passed. If that is only work.md, specs/, notes/, mockups/ or runner/charter.md,
  it merges at once with no new check and queue.log says "no new check: since it passed, main gained only work.md, specs
  or notes". Any other file, a file moved out of the code, a git error, the first check and a check after a fix session:
  checked again, as now. The restart decision now counts a moved file under both its names too. Tests: a work.md-only
  commit on main merges after one check; a runner/ change and a code file moved into notes/ check again. Live at the
  runners' restart.
- **The watchdog counts a build's own steps as signs of life.** *(S · bug)* 38c9f15: The stuck check, for the watchdog
  and the In flight card alike, now takes the newest step in a running Claude session's own steps file as a sign of
  life, just like a new line in queue.log. A build, fix, rebase or triage session is stuck only when its steps stop too.
  A build that reviews its diff for 20 min, with a step every minute, no longer gets a doctor or an amber "stuck". A
  parse check, a push or a release still counts only its lane's lines. When a doctor ends a hung process and the session
  goes on, a later hang of the same build gets a doctor again, not nothing. The doctor's task now says "no new line or
  step from it since". The watchdog starts again on its new files by itself; the board reloads by itself.
- **The tools runner reads a queue item written as a bullet.** *(S · bug)* 100ab28: The groom now numbers a Queue item
  written as a bullet ("- **title** …") before it sorts, so the runner reads it; queue.log says "groomed the tools'
  queue: numbered (it was a bullet): <title>", and the feature runner's WORK.md commit counts these apart from the
  moves. A Queue line the tools runner still cannot read is said once in queue.log ("the tools' queue has a line it
  cannot read as an item …"), and while one is there it never says the queue is empty. An item whose bold title never
  closes no longer breaks the groom, done or park, and a line glued under a finished item stays in the Queue instead of
  leaving with it. The doctor's task now names the numbered form. Live at the runners' restart.
- **The watchdog does not count the Mac's sleep as stuck time.** *(S · bug)* b1e6259: The watchdog now notes at each
  look how long the Mac has slept (state/.mac-sleep), and its stuck check leaves that sleep out of a stage's run time
  and quiet time, for every lane: a stage is stuck only after three times its usual time awake. A suite 52 min old that
  slept 48 of them gets no doctor; one that hangs after a night asleep is stuck for its time awake, and its queue.log
  line, its doctor's prompt and the board's amber stage give that time awake. A failed or slightly low sleep reading
  keeps the notes. The board reads the same notes and goes live by itself (devboard 1.12.2); the watchdog starts again
  on its new files by itself.
- **The tests job's 8 bug items a run count only new ones.** *(S · bug)* 12a585b: The tests job queues at most 8 new bug
  items per release, and a test already in the queue no longer takes one of the 8: it is still named in the log as
  already queued, and the run goes on to the failures after it, so a long list is queued 8 at a time across releases
  instead of the first 8 forever. An item the queue refuses takes no place either, but after 8 refusals the run stops,
  so a broken queue cannot be tried hundreds of times. The log line at the limit now says "more than 8 new failures".
  Live at the runners' restart.
- **ship.py --remove finds a bug item in the Bugs list too.** *(S · bug)* 33f1534: ship.py --remove now drops the item
  from the Bugs, the Queue or Waiting for the maintainer, and renumbers that list, through the same code as
  queue-remove.py (runner/queuefile.py). It matches the whole title, so a longer title that starts the same stays. A
  title in no list is refused and nothing is written, the release notes included. The look check works for a Bugs item
  too. The bug runner no longer needs queue-remove.py by hand. Live at once: build sessions call ship.py fresh each
  time.
- **The groom's drops never share a file name.** *(S · bug)* 0112d39: The groom's drop now never writes over a remove
  file still waiting in a runner's inbox: when two titles start alike for 40 letters, the second file gets a number (-2,
  -3), so each dropped item really leaves its list. Dropping the same title again keeps the file already waiting instead
  of writing a second one. Live at the next groom; nothing to restart.
- **The board's doctor alarm names the lane and when a doctor is free again.** *(S · behaviour)* 567b996: The board's
  Stuck card now has one line for each lane that used all 3 of the watchdog's doctors in 12 h, as "tests job: 3 of 3
  doctors used, next free at 17:09" (its oldest try plus 12 h). The line is amber while that lane runs. It is red, with
  a toast, only while the watchdog would see the lane gone or stuck: not when you turned it off, stopped it, or it is
  restarting. The line goes when a try ages out, and the Doctors count under Waiting turns red only in the same case.
  The board and the watchdog now share one lane table and one stuck rule (devboard/hooks/reader/watchlanes.ts and
  lanehang.ts), so they always agree. Devboard 1.12.3: the board reloads by itself, and the watchdog starts again by
  itself on its changed files.
- **ship.py --in-progress drops the other runner's Next line.** *(S · bug)* 8b342de: A runner's ship now changes only
  its own line under WORK.md's "In progress": the bug runner's (from ../pr-watch-work/bugs) its "Next bug:" line, the feature
  runner's its "Next:" line. The other line and the rest stay, and a missing line is added in its place
  (runner/nextline.py). When the two runners' ships meet, the WORK.md merge keeps both new lines instead of asking a
  session to settle a clash; both changing the same line still clashes as before. The build prompt says so. Live at the
  runners' next ship: ship.py and the merge run fresh each time.
- **ship.py asks for a side-by-side picture from a build that shows nothing.** *(S · bug)* 78b9a7a: ship.py no longer
  asks for a side-by-side picture when the item says "Nothing visible yet". Such an item names a mockup only as the look
  of a later part. An item that names a mockup and shows a part is still refused without one. So is an item that says
  "nothing visible changes beyond" one part. The build prompt says the same. The refused build of "PR Watch keeps a log
  of what moved" can now ship as it is. Live at the next build session after the merge.
- **mock.py draws links and buttons unlike the app.** *(S · bug)* 97a5c71: mock.py now puts a mockup's styles together the way the
  page's server does (pictures/pagecss.py): common.css sits inside the page's base layer, then each part's own styles,
  so a part's rules win again, as on the page. A mockup of the Merged list now has titles in the text colour, not blue,
  lines as tall as on the page, and a Clear all of the page's size. Parked on a clash with b0dc3ea (mock.py's own UI_CSS
  fill), rebased by hand: pagecss fills /*{{UI_CSS}}*/ too, so that helper went. Live from the next mock.py run.
- **A runner stopped by the usage limit waits until the limit resets, not a fixed 30 min.** *(S · bug)* a315a6a: A
  session stopped by the account's usage limit now waits until one minute after the limit resets, read from its message
  ("resets 8:50pm (Europe/Athens)", "will reset at 3pm", or the older time stamp), and the log says "again at 20:51
  (the limit resets 20:50)". No time in the message, or a reset more than 5 h away: 30 min, as before. This holds for
  the feature, bug and tools runners' builds and for the fix sessions of a ship and of a tools check; the watchdog's
  doctor waits the same way but at most 30 min, so the watchdog keeps looking at every lane. One shared reader,
  runner/ts/limitwait.ts, with tests for a reset past midnight, a change of the clocks and a message with no time. Live
  at the runners' restart.
- **shoot.py --scan stops on a colour from color-mix().** *(S · bug)* 80a0023: shoot.py --scan now reads a colour as
  Chrome gives a color-mix(), color(srgb r g b / a), and gets its contrast. A text whose colour or background it cannot
  read (oklch(), a channel with no number) is skipped, and the scan goes on. The scan now has its own file,
  pictures/contrast.js, with a test that runs it on a page with color-mix() colours in the headless browser. Live at
  once: shoot.py reads it at each run.
- **An item built in parts no longer stops the runner as "no progress".** *(S · bug)* ee240ec: The feature and bug
  runners now count an item's builds by its whole text and their own "Next:" line in WORK.md, not by its title. A part
  built changes one of them, so the one-look item can build parts 3 to 5 without a stop. Parts 3 and 4 changed only the
  "Next:" line, so the text alone was not enough. An item that does not change still stops before its third build. The
  tools runner counts by the item's text in work.md. The build prompt now tells a part's builder to write "Part N built"
  in the item and to name the next part. Live at the runners' restart. Found, not queued: a part ships without --remove,
  so ship.py does not check its side-by-side picture; a tools item for a ship.py --part would close that.
- **Each runner pauses on its own: a Pause on each In flight card, its session goes on where it stopped at Resume.** *(S
  · feature)* 6a480b5: Each In flight card (the runner's, the bug runner's and the Dev tools fold's) now has its own
  Pause beside Watch: it ends only that runner's Claude session, starts no new session or item for it, and at Resume the
  same session goes on where it stopped; the other runners go on, and a push or release under way (a rebase in it too)
  finishes first. The card then shows Resume and "Paused by you since 21:04", its edge goes calm, /progress lists it
  under Paused, and the watchdog sends it no doctor until Resume. The top line's Pause still pauses every runner, and
  its Resume leaves a runner paused on its own as it is; Start clears every pause. By hand: run-queue.sh pause or resume
  with queue, bugs or tools. The board reloads by itself; the runners' side is live at their next restart.
- **runner/ship.py runs by its path, as the build prompt calls it.** *(S · bug)* 0c66000: A build that runs ship.py by
  its path, as the prompt says, no longer gets "permission denied". ship.py got its missing #! line and is executable in
  git. Eight other scripts that start with #! were not executable either: the picture tools shoot.py, page-shots.py and
  panel-states.py, board/progress.py, usage.py, and runner/park.py, queuefile.py and settings.py. They are now. A new
  test fails when a script that starts with #! is not executable, or when a prompt names a script that is missing or has
  no #! line. ship.py's own tests now run it by its path. Live at once for the next build; nothing to restart.
- **ship.py refuses a build whose CSS sets the hand cursor.** *(S · bug)* c4d0d8f: ship.py now refuses a build that adds
  `cursor: pointer` under PR Watch's dashboard/ folder, vendor/ aside. It names each line as file and line number,
  writes nothing, and says it with the other refusals at once. A line the build takes out, or one the item before
  committed, does not count. The build prompt's look step now says to leave a mockup's `cursor: pointer` out: a plain
  control has the arrow, as in a Mac app. What ship.py and lookcheck.py read of a build now sits in runner/builddiff.py.
  Tests: a changed, new or staged file with the hand is refused with its line; one without it ships. Live at the next
  build session after the merge: prompt.md and ship.py are read as each session starts.
- **An item built in parts says so on the Queue card and which part is in flight.** *(S · behaviour)* 3ec96de: The In
  flight card now names the part of an item built in parts: "One look across the app, part 2 of 5: the main page's rows,
  Reviewing now, the header row and the side column", cut at the card's width. While a part builds, the board reads it
  from the WORK.md the build starts from: the "Next:" line, else the item's own text. From Check to Release, it reads
  the part from the commit's subject, "part 1: …". The next build, the built one waiting and the held one say their part
  the same way. On the Queue card, the item's line ends "5 parts · 1 shipped", grey, before its size and kind. It counts
  as shipped each part named by a released commit, never more than the item has built. Items with the same words before
  their colon, like the ten "Move-out:" items, stay apart. The warning for a costly build comes once per part, though
  the card's words change at Check. The build prompt now asks for the three phrases the board reads: "Built in N parts",
  the commit's subject, and the "Next:" line. An item with no parts looks as before. The board reloads by itself
  (devboard 1.14.0). The prompt change applies at the next build session.
- **A failed checkout in the tests job tries again and never skips the release.** *(S · bug)* 7a4b04c: The tests job now
  checks out a release before it starts the run. When the checkout fails, the release stays untested and the next look
  tries again. The queue.log says so once: "tests vX: no checkout, trying again". An index.lock in ../pr-watch-work/test that
  no git holds and that is older than 10 min is removed, and the checkout is tried once more. A lock that a running git
  holds stays. The board's reader ends a run at that line, and at "tests vX: failed; vY is out already". So the watchdog
  no longer sees a stuck suite there and sends no doctor. After a run that was cut off, the card names the last run that
  ended, and the cut release shows as next. The board part (1.14.1) reloads by itself; the tests job's change is live at
  the runners' restart.
- **The usage card reads as two lines of one shape: the 5-hour window, then the week.** *(S · polish)* 2d9970d: The
  Usage card now shows the 5-hour window's line and bar first, then the week in the same shape: "Week 44 % · 16 %
  ahead", its % under the window's, over a thin bar with the calendar ┃ and the pause ┇ marks. Under it, grey lines each
  led by its mark: "┃ calendar 28 % · resets Mon 07:59", "┇ pause 53 % · gate [on] 25 % ▲▼", and "no pause from Sun
  19:59"; while builds wait, "on pace again about Thu 14:20" sits above that last line. Gate off reads "┇ gate [off] 25
  % ▲▼ · builds never pause". The separate legend and the Resets and Gate rows are gone. A line that does not fit drops
  its last part; the gate's box always stays. The calm one-line view is unchanged. The board reloads by itself (version
  1.14.2).
- **Released fills the side column under Usage; Waiting takes the row under the queues.** *(S · polish)* 7a5e1bb: On the
  wide board the side column is now Tests job, Usage, then Released, and Released shows as many releases as reach the
  bottom of In flight and Bugs in flight, never fewer than 3, with no blank rows; its ▲ ▼, the wheel and the keys move
  by that many (devboard/hooks/fit.ts, whose row count the queue cards' "fit" can reuse). Waiting on the side runs alone
  across the full width under Queue and Bugs, so the empty lines below Usage are gone. In the narrower side column,
  Released's title shortens to "1 new · 1–6 of 20", then to "1–6 of 20", so where you are in the list stays readable.
  The narrow board is one column as before, 3 releases at a time. The board reloads by itself (devboard 1.14.3); nothing
  waits for the runners' restart.
- **Each queue card has a dropdown for how many items it shows; the dev tools queue fits In flight's height.** *(M ·
  feature)* 1b647bb: Queue, Bugs and the dev tools' Queue each have a dropdown in their title line, before ▲ ▼: "QUEUE
  10 waiting 4 ▾ [ ▲ ] [ ▼ ]". The choices are 4, 6, 8, 10 or all; Queue and Bugs start at 4. The dev tools' Queue has
  one more choice, "fit", and starts there: it shows as many items as its In flight card beside it is tall, less the
  title line, never fewer than 4, and 4 when the two cards are one over the other. A card is as tall as what it shows,
  with no blank rows, so Queue and Bugs now each end at their own height. ▲ ▼ show only when items are hidden, and they,
  the wheel and the keys move by the number shown. The dropdown opens where it is, as the runner settings dropdowns do.
  A click on a card's title or edge still selects the list. The pick is kept when the board reloads. The board is
  version 1.15.0 and reloads by itself; nothing waits for a runner restart.
- **A runner stopped after its item stays stopped when the runners restart on new files.** *(S · bug)* faf299c: A
  restart on new runner files now leaves alone a runner you stopped after its item (its STOP, STOP-bugs or STOP-tools
  file there first): it gets no restart mark, ends after its item and stays stopped; the tools runner restarting itself
  the same. A stop, stop-bugs or stop-tools while a restart waits takes that runner's mark away too. The restart's line
  names both, for example "restarts after its item: pr-watch-queue · stays stopped: pr-watch-bugs", and the tools
  runner's queue.log line carries it. When no runner is left to restart, the tools item goes Done at once instead of
  waiting all night. Live at the runners' restart.
- **A release that main moved under is cut again at once, and a failed release keeps its own log.** *(S · bug)* 3ba8b58:
  When a release fails because someone else pushed to main during the cut, the runner now cuts it again at main's new
  head, 3 times at most, and says "main moved during the cut: cut again at <sha>" in queue.log; no doctor starts for it.
  A release that fails with main in place, or after its own tag went out, still says "release <version> failed" and gets
  the doctor. Each failed cut's log is kept as sessions/release-<version>-failed-<HHMM>.log and the failed line names
  that file, so the next cut of the same version no longer wipes the reason. Live at the runners' restart.
- **Each queue sits under its own In flight card: Queue under In flight, Bugs under Bugs in flight.** *(S · polish)*
  be3aa73: Wide, the board's left column is now In flight, Queue, Bugs in flight, Bugs, each as wide as the column; the
  row with Queue beside Bugs is gone. The side column stays Tests job, Usage, Released, and Released shows more releases
  because it still reaches the left column's bottom. Watch stays under the two top columns. Narrow, one column: In
  flight, Queue, Bugs in flight, Bugs, then Tests job, Usage, Released and Waiting. preview.txt redrawn; README and
  specs/devboard.md say the new order (devboard 1.15.1). The board reloads by itself; nothing waits for the runners'
  restart.
- **A hit layer ends at its card's bottom when the pane is scrolled: what lies below takes its own clicks.** eb06e45:
  With the dev board scrolled down, each card's click layer now starts at the card's first row in view, so a card partly
  scrolled away no longer steals the hover and clicks of the rows under it (such as Pause and Watch under a tall In
  flight card); unscrolled, nothing changes. The board sets this from the pane's own scroll each time it draws (new
  hooks/ui/scrolled.ts), with tests for a scroll inside, above and below a card. Board version 1.15.2, live at
  /reload-plugins. Not run here: the real-click check in tmux (a build may not start a tmux session).
- **One In flight view and one queue view for build, bugs and tools; the tools' queue sits under their In flight.** *(M
  · polish)* 6c1243e: The runner's, the bug runner's and the tools' In flight cards are now one card drawn from each
  lane's definition (its title, its stages, its state words, its edge, its Pause and its Watch), each lane its In flight
  over its queue, as wide as each other. What the maintainer sees: the bug runner's and the tools' cards look like In
  flight, with a "now" over the bar and the stages as cards where wide and as lines where narrow; in the Dev tools fold
  the tools' Queue sits under their In flight, both as wide as the fold, and picks 4, 6, 8, 10 or all like the other
  queues ("fit" is gone, a kept "fit" goes back to 4); nothing in flight, the tools' card says "Nothing builds now." A
  new lane or a new stage is a new entry in the definitions, no new component. preview.txt redrawn; README and
  specs/devboard.md say it (devboard 1.16.0). The board reloads by itself; nothing waits for the runners' restart.
- **The ship check runs test_docs when a build changed the README or docs.** *(S · behaviour)* f43a49b: When a build
  changes README.md or anything under docs/, the runner's ship check now also runs PR Watch's own tests/run.sh test_docs
  on the commit in the fix folder (cleaned first), after the scripts parse; a README grown past its limit is caught
  before the push, not on the tests job after the release. queue.log says "<sha> passes test_docs" or "fails test_docs"
  (log in sessions/docs-<sha>.log); a failure gets one fix session of its own, then the item parks, and a build that
  changes no doc runs nothing new. The dev board shows the docs result in the In flight Check stage and the log, and the
  watchdog treats the docs fix session as the Check, not a stuck Push. Live at the runners' restart; the board reloads
  by itself.
- **A runner session cannot schedule a wakeup, so it ends at its answer.** *(S · bug)* e113de9: Every runner session
  (builds, fix, rebase, doctor, triage, groom, the tools runner's) is now started without ScheduleWakeup, CronCreate and
  CronDelete, on its first run and when it goes on with --resume. A session can no longer set a wakeup that keeps claude
  -p up after its answer, so the runner gets the answer at once and the watchdog no longer sees it stuck (2026-10-10: a
  build said READY at 23:57 and stayed up to 00:14). Live at the runners' restart.
- **The queues fade the items the 5-hour window or the week will not reach, under a line that says when it resets.** *(M
  · feature)* 5a479d4: Each item in the Queue, the Bugs and the tools' Queue is now expected to cost what the last 10
  builds of its size and kind cost on their own (each build session and its agents), else of its size, else of all; an
  item in parts counts once for each part left, and the item being built counts what it still needs. The runners take
  their items in turn, and a runner stopped or off takes none. Where the costs pass what is left of the 5-hour window, a
  dim line "── window resets 03:50 · ≈ 6 % left ──" sits over the first item it will not reach, and the items under it
  are dim. Where they pass what is left of the week, a second line "── the week runs out here · resets Mon 08:00 ──"
  appears, and the items under it are dim grey. With the gate on, that line says "builds pause here for the week's pace"
  and sits where the next build would start past the pause. There is no line when everything fits. Each item's ≈ % of
  the window is in the read, but the board has no hover to show it. The builds' costs are read once each and kept in
  state/.build-costs.json, so the lines show a minute or two after the first read. Board 1.18.0: the board reloads by
  itself; the runners restart after the merge, since the reader changed.
- **The board's runner row says "paused by you" while you paused that runner.** *(S · bug)* c841e09: The row under the
  board's top line now says "paused by you" with an amber dot for each runner you paused: all three when you press the
  top line's Pause, or just one when you press Pause on its own In flight card. Before, it said "running" or "building"
  while the runner was paused. A runner that stopped or is not running still says so. The usage gate's pause and the
  no-network pause read as they did before. The board reloads by itself.
- **The dev board's short Usage line says "1 % behind", not "on pace · 1 % behind".** *(S · bug)* 18abd9f: by hand,
  between two tools builds (the maintainer, 2026-10-12: "yes, do it by hand after the build merges"). The calm line
  and the card share one pace: "N % ahead", "on pace" or "N % behind". No version bump, so the build in flight does
  not clash; the board reloads by itself.
- **A runner you paused takes no turn in the queues' fading.** *(S · bug)* c9c90fa: The queues' fading now leaves out a
  runner you paused, as it already did a stopped one. This covers all three runners when you press the top line's Pause,
  or one when you press Pause on its own In flight card. Before, a paused runner still took its turns, so the Queue and
  the tools' Queue faded sooner than they will. On 2026-10-12 the bug runner, paused since 2026-10-10, did that. A
  paused runner's list gets no line, and Resume gives it its turns again. A pause because the network is down keeps its
  turns. The board reloads by itself.
- **The board's dropdowns open over the card and pick on a click, not Enter.** *(M · behaviour)* b552de8: Every dropdown
  on the dev board is the board's own now, not Claude Code's Select: the queue cards' "4 ▾" and each runner's model and
  effort. A click opens the list over the card and nothing moves; a click on an option picks it and shuts the list; a
  click elsewhere, another button or Escape shuts it with nothing picked. Up and down move between the options and Enter
  picks. Near the bottom of the pane the list opens upward. Live once the board reloads by itself (devboard 1.19.0).
  What waits: a check with real clicks in a terminal, since a build session may not start tmux; then, once live, a copy
  of the dropdown goes into create-mod's template, and that skill's Select note names it.
- **In Ghostty the dev board draws thicker block bars and the week as a chart; other terminals keep today's look.** *(M
  · feature)* c0157b6: In Ghostty the board's bars are now thick half blocks, with thin marks for the calendar, now and
  the gate, and the fill ends at half a cell. The Usage card's week becomes a 6-row chart: what is used so far, the
  calendar's diagonal, where builds pause (none with the gate off), a dot at now, and the day names under it. The chart
  comes from the new usage.py --series, read only while the board is open in Ghostty. IntelliJ's terminal, Terminal.app
  and the desktop app keep today's bars and the one-row week. The board reloads by itself; the chart's line needs no
  runner restart.
- **Each runner shows what it used, in % of the week; a build in flight shows its own cost in %.** *(M · feature)*
  8a170fe: The dev board's runners line now shows each runner's own use of the week after its state, then the rest: "●
  runner: running · ≈ 31 % ● bug runner: building · ≈ 9 % ● tools runner: building · ≈ 4 % others ≈ 6 %". A runner
  counts its own build, fix and rebase sessions and their agents. The doctors, the errors triage and the groom count as
  others. The board reads each session's own logs from the week's start and keeps the sums per session, so a read stays
  cheap all week. The first counts show about a minute after the board loads. Each In flight card, the tools one too,
  now says its build's own cost in % of the week: "this build ≈ 2.1 %, usual ≈ 0.8 %", amber at twice the usual. The "≈"
  shows while the Usage card is an estimate; with no calibration the cards show M units as before. Where one line is too
  short, the runners line goes on more lines. The board reloads by itself; nothing waits for a restart.
- **The In flight bar is one unbroken bar with air around it: the "now" mark no longer cuts a gap in it.** *(S · bug)*
  fe251d2: The journey bar has no "now" cell any more: the running stage's fill ends at now and the "now" word above
  marks that column (a held stage: the word over its start), so in Ghostty the bar no longer shows a thin line with
  empty space on each side; the tests job's bar is the same. Every lane's In flight card (build, bugs, tools) has a
  blank line between the facts line and the "now" line (or the bar, when nothing runs) and one under the bar, before the
  stages, wide and narrow. The board reloads by itself (version 1.21.1); nothing waits.
- **A runner that waits says what for, in queue.log and on its In flight card, instead of "Nothing builds or ships
  now".** *(S · bug)* 5f87349: The ship lock now keeps who holds it and for what beside its pid ("the bug runner:
  release v1.154.3", "a doctor: push and release of abc1234", "the runner: queue change"). A runner that waits for it
  says so once in queue.log ("waits for the bug runner's release v1.154.3, then pushes the queue change"), again only if
  another takes the lock meanwhile. A doctor's wait names the doctor, so no runner's card shows it. With nothing in
  flight, the runner's In flight card now says what it waits for instead of "Nothing builds or ships now.": the lock
  ("Waits for the bug runner's release v1.154.3." over "Since 13:25. Then it pushes the queue change."), stopped and
  why, paused by you, the health check red, or the usage gate with when it looks again. "Nothing builds or ships now."
  stays only when the runner has nothing to do. The bug runner's card shows its lock waits the same way, and no longer
  says "waiting for a bug" while it waits for the lock. The doctor's prompt names what the lock's holder does. The board
  reloads by itself; the queue.log line and the lock's note are live at the runners' restart.
- **The queues' pause line says when builds go on; a week line shows only where the week really runs out.** *(S · bug)*
  fabd493: With the gate on, the line in each queue where builds pause now says when they go on, for example "builds
  pause here · go on ≈ Tue 09:00": the time the calendar, climbing about 14 % a day, lifts the pause point over what the
  items above it cost, each queue its own time, to the nearest 10 minutes. It still says "no pause from Sun 20:00" when
  the week's last 12 h come first. A second line, "the week runs out here · resets Mon 08:00", shows only over the first
  item the whole week does not reach, and none when everything fits. The pause line now uses the exact calendar, as the
  gate itself does, so it no longer shows a pause the gate would not make. The window's line and the faint items stay as
  they were. The board reloads by itself.
- **The Dev tools card says what the tools runner delivered: a "Last done" line and a Done view of today's items.** *(S
  · feature)* 37e634f: The Dev tools fold now shows what went live today. Its In flight card ends with "Last done
  <title> · 15:30", like the build lane's "Last release", whether an item builds or not. Under its Queue, a new Done
  card lists today's items, newest first, each with its time and its commit; it scrolls like Released. The fold's head
  counts them, even when folded ("3 done today · 6 waiting"). The board reads the tools' main's own "work.md: <title>
  done (<sha>)" commits since midnight, so an item merged by hand counts too. An item that still waits for the runners'
  restart shows only once it is live. With nothing done today there is no line and no count, and Done says "Nothing done
  today." Dev board 1.22.0; the board reloads by itself.
- **A scroll step reuses the board already laid out: it only cuts a new window from it.** *(S · bug)* 34f02f0: The dev
  board now keeps the board as last laid out while what it is drawn from stays the same: the read, the width, the folds,
  each list's first row, the list selected, the picks, the open dropdown, the notifications, the model list, the
  surface, the theme and the motion frame. A redraw that only scrolls the pane cuts a new window from that board instead
  of drawing it again (13 ms a step before, about 5 ms with it kept), so scrolling the pane is smoother; any change in
  those lays it out again, a pulsing border's redraws too. Live at the next /reload-plugins (devboard 1.22.1); the board
  reloads by itself.
- **The errors triage marks an error that comes back after its fix shipped, and queues it again naming that fix.** *(M ·
  feature)* a81cdd4: The errors triage now has a sixth outcome, "back". It is for an error whose fix already shipped,
  found in PR Watch's release notes by title and cause, and that happened on that version or a later one. The version
  comes from PR Watch's update lines in its actions.log. The triage queues a new bug item for it. The item opens with
  "Came back after <fix's title> (vX.Y.Z), commit <sha>", so the builder starts from why that fix did not hold. An error
  from before the fix stays "already" or "known", as before. On the board's Errors card, such an error's line is red, "→
  came back after v1.156.3: <title> · queued", and is followed like a bug until it is fixed again. The card's heading
  starts with "1 came back this week". /progress adds one line under Running now: "Errors 1 came back this week, after
  v1.156.3: <title>". The board reloads by itself. The triage's new step goes live at the runners' restart.
- **The Usage card's week chart has a Day view: today hour by hour, and when builds pause at the current pace.** *(M ·
  feature)* 79fe230: In Ghostty the Usage card's "Week" is now a dropdown, "Week ▾", with Week and Day; the pick is kept
  across reloads. Day draws today from the reset's hour to the same hour tomorrow, with a line every hour, the hours
  every 3 h under it, and the same lines as the week. A dotted line runs from now at the last 3 h's pace up to the pause
  line, or up to 100 % when there is no pause line; a ring marks where they meet, and that time shows in the hours row.
  One line under the chart says it: "At the last 3 h's pace, builds pause at about 20:45.", or that nothing happens
  before the day ends. Other terminals keep today's card. usage.py's hourly series now also gives the week's start, so
  the board shows the Week view until its next read after the runners' restart. The board reloads by itself. Not checked
  here, since it needs a real window: that the open dropdown list shows over the chart in Ghostty.
- **Every list on the board is drawn by one list parent: the same title line, rows dropdown, ▲ ▼ and border.** *(M ·
  polish)* 777a3cd: Queue, Bugs, the tools' Queue, Released and the tools' Done are now all drawn by one list card: the
  same title line with its words, the same rows dropdown (4, 6, 8, 10, all), ▲ ▼ only when the list holds more than it
  shows, and the same blue border once selected. Released and Done get the dropdown, and their pick is kept across
  reloads like the queues'. Before a pick, Released still fills the side column, and its dropdown says how many rows
  that is ("16 ▾"); after a pick it shows that many. Released has no way back to filling once picked, as the item asked.
  Live at the board's next reload, which happens by itself; nothing waits for the runners' restart.
- **The build prompt asks for update-skill, which a build cannot start.** *(S · bug)* 63accc4: A PR Watch build that
  changes a skill now runs update-skill's check script on it by its path, before and after its change, and fixes each
  check that fails only after the change. It no longer tries to start update-skill itself, which the Skill tool refuses
  in a build; that skill's knowledge refresh and version stamp stay with the maintainer. A new test makes sure no runner
  text names a skill that only the maintainer can start. Live at the runners' restart.
- **Side-by-side pictures put the mockup's real names into PR Watch's tracked files.** *(S · bug)* 9ea462f:
  side-by-side.py now draws the mockup half again from the mockup's page, with neutral names: ticket keys become API-,
  and repos, logins, hosts and teammates' names become the gallery's words (pictures/neutral.py,
  pictures/neutral-words.txt). A screenshot inside a mockup is blurred. A mockup with no page is refused, unless the
  build read every word (--as-drawn). Builds give the whole accepted picture, with --mockup-clip for a part. --redraw
  keeps an old picture's built half and redraws only its mockup half. A failed run keeps the old picture. The maintainer
  sees "names made neutral" over the mockup half of new look pictures. Waits: the pictures already in PR Watch's
  tests/looks/ are redrawn in a PR Watch commit, asked of its pr-watch-dev session. Live at the next build after the
  merge.
- **The queue's "builds pause here · go on ≈" line ignores the time the builds before it take.** *(S · bug)* a1e226d:
  Each queued item now has an expected start: its runner's usual build time (the In flight card's "of ~N min") for each
  item before it in that runner, the item being built its time left. An item is under the pause line only when what
  starts before it, in any runner, is still above the line at that start, and its "go on ≈" time is never before that
  start. An item that starts in the week's last 12 h gets no pause line. So the screenshot's case, two L builds that end
  after the line has climbed past them, shows no pause line over item 3. The window's and the week's lines stay as they
  were. Live on the board as it reloads by itself (plugin 1.25.1).
- **The Errors card says "bug queued: <title>" for ever when that item was dropped and queued again under a new title.**
  *(S · bug)* 3ae945c: The Errors card now reads the bug runner's drops. A bug that was dropped and queued again under a
  new title in the same change follows the new item and says its title, "→ bug queued: <new title> · fixed in v1.152.2".
  The pair is found in the bug runner's inbox, or in its done folder once moved: a removal and an item with the same
  name, or written in the same 10 minutes. The new title must be in that same "WORK.md: queued" line. A bug dropped with
  no new item says "dropped" and counts as done, so × clears it. The groom's removals never pair with an item.
  errorwatch.py --list and --clear say the same (runner/requeued.py, the board's reader/requeued.ts). PR api #196's two
  errors will show their new titles and releases. The board reloads by itself; errorwatch.py uses it at its next run.
- **The usage gate lets a build start only if there is room under the pause line for it, counting the builds still
  running.** *(S · bug)* 0e37bcb: A build now starts only when there is room for it under the pause line. Room counts
  the week used, what the other runners' builds still need, and its own expected cost. A runner the gate lets go leaves
  a claim that the others count until its build starts, and the runners ask one at a time. So three runners no longer
  all start the moment use drops to the line. A waiting runner shows "waits for room · about 02:10" on the board, and
  the board's pause line follows the same rule. Live at the runners' restart; the board reloads by itself.
- **Usage's Day chart shows the gate's room at now: the running builds and the next one stacked on your use, green when
  it fits, red with a ring when it waits.** *(S · polish)* 843abc0: The Usage card's Day view now draws a bar on your
  use's dot, at true size on the chart's scale: what the running builds still need in the week's colour, then the next
  build's cost on top, green when it fits under the pause line, red when it waits. When it waits, a dotted line runs
  from its top to an amber ring where the pause line reaches that height, and the hour row gives that time in amber, to
  the minute, as the runner's own "waits for room" says it. A new line under the chart says "next build fits" or "next
  build waits till 03:40". The figures are the runners' gate's own: the exact week used, what the builds in flight still
  spend, and the next build of a runner that takes turns, a waiting runner first. No bar with the gate off, in the
  week's last 12 h, or with no next build. The board reloads by itself.
- **Usage's "builds pause at about 03:00" can be 30 min off either way: the week's % it starts from is a whole number.**
  *(S · bug)* 486e89e: Anthropic gives the week's % whole, so usage.py now keeps when that whole % last went up and adds
  what this Mac used since then, at most up to x.9 (37 % reads 37.0 to 37.9). The gate, the Day view's pace and its
  "builds pause at about" time, the card's ahead or on pace words and the queue's "go on" times all count from that
  figure, and still do after a failed fetch. The % the board shows stays whole. The Day view's time now rounds to the
  nearest 10 minutes, like the gate's go-on time. The board reloads by itself; the gate and the runners use it at the
  runners' restart. The tenths start at the next time the live % goes up.
- **A long notification is cut where it says what happened: "Bug runner: Settings says … while Claude… has co…".** *(S ·
  bug)* ef4a346: The opened Notifications card now shows each note whole: a long one wraps onto as many lines as it
  needs, the next lines under its text (not under the time), the × on its first line; the folded card stays one line.
  The costly-build note keeps the item's whole title and an inbox note its whole reason (no more cut at 60 and 110). At
  80 columns the text has 61 columns, so a 200-character note takes 4 lines. Board 1.26.2; the board reloads by itself.
- **The dev board drops a tools item whose title wraps onto a second line; the runner still builds it.** *(S · bug)*
  b0b941d: The dev board now reads list items as the runner does. A title may run onto the next lines, and its size and
  kind may come later in its text. The tools' Queue, the Queue and the Bugs list such an item now, its title on one
  line. Waiting, the groom's questions, the spec link and the parts count find it too. An item with no size and kind
  shows as well, with a blank where they go: the runner builds it all the same. Nothing waits: the board reloads by
  itself.
- **The Waiting card's Flaky count holds every flaky test ever logged; it counts only the last 7 days.** *(S · bug)*
  95ce274: The Waiting card's Flaky row now counts only the flaky tests logged in the last 7 days, each test once, by
  the date on its own line in flaky.log. Its "last" names the newest of them. With none in that week, the row is gone.
  flaky.log itself keeps every line. Today's "Flaky 5" from 10-05 and 10-06 drops out once those lines are over 7 days
  old. The board reloads by itself.
- **/devboard is "Unknown command" in a session whose folder is under pr-watch or pr-watch-tools, not at their top.**
  *(S · bug)* 062004e: The board now starts in any folder under the pr-watch clone or dev/, such
  as pr-watch/bin or dev/runner, not only at their top; folders with the same start beside them
  (pr-watch-dev, pr-watch-bugs, ../pr-watch-work/tools) and sessions nobody types in stay out as before. The check has its
  own file (devboard/hooks/places.ts) with tests, and the board's version is 1.26.5. What the maintainer sees:
  /devboard, /progress, the status line and the pr-watch-dev name in a session opened in a subfolder; live at the
  session's next plugin load.
- **The queues' "builds pause here" line is yellow, as the pause line in Usage's chart.** *(S · polish)* dacca56: In
  each queue on the dev board (Queue, Bugs and the tools' Queue), the "builds pause here" line, its rule and its words,
  is now drawn in the theme's warning yellow, the same colour as the pause mark in Usage's chart, so the two read as one
  meaning. The "window resets" line and "the week runs out here" line stay dim, and the items under the pause line keep
  their fade. The board reloads by itself; nothing waits.
- **A click on any dev board card's header folds the card; no more Show and Hide buttons.** *(M · behaviour)* c2212ba:
  parked by the tools runner on 2026-10-10 for clashes with main, rebased by hand on 2026-10-13 (the maintainer: "yes,
  rebase it", "and add an arrow before the cards title indicating that it's hidable"). Every card with a title line
  folds by a click on it and shows a dim ▾ or ▸ before the title, including the Done list and both Watch cards that came
  after the branch; folds.test.ts fails for a future card without it. Board 1.26.7; every board check passes.
- **Only one Mac's runner builds at a time: it holds a lock on origin, and another Mac's runner waits and says who holds
  it.** *(S · behaviour)* bb22bf9: Before each build a runner now takes refs/runner/lock on origin, a commit whose
  message is "<host> <time>", pushed with a lease so only one of two pushes wins. The health loop renews it every 5
  minutes while a runner runs and lets it go once none does; Stop lets it go too. A lock not renewed for 30 minutes is
  free. When another Mac holds it, no build starts and no queue change is pushed; queue.log, run-queue.sh status and the
  dev board's top line (in amber) say "another Mac runs the builds: <host> since <time>", and it tries again every 5
  minutes. With no network it keeps the lock it holds and starts nothing new until it can renew. What it found is in
  state/origin-lock.json. Tests run two Macs on one fake origin. Live at the runners' restart; the board reloads by
  itself.
- **The runners' states and their session settings sit in one Runners card, each in a card of its own; the states one
  per line, in columns.** *(S · polish)* 160f8a7: The board's top now holds one RUNNERS card across its width, with
  Pause and Stop (Start once stopped) at the right end of its title line; the top line keeps only its name and live
  time. Inside it, the NOW card shows each runner on its own line in columns, so the dots, states and shares line up:
  names padded, states at one spot, each runner's share of the week right-aligned in the last column, then the others'
  share and the watchdog's line. On a narrow board a long state is cut with …, never the name or the share. Under it,
  the SETTINGS card holds the model, effort and workflows rows, working as before. The Stopped, By you and Paused
  banners stay under the card and no longer repeat the states. Every new card folds from its title. Dev board 1.29.0; it
  reloads by itself.
- **A build's expected time comes from past builds of its size and kind, not its runner's last 10 builds of any size**
  a6af6e9d: Built by hand in the dev session.
- **Pause here: the preview is a row of its own before the item; none where a pause stands; the placed line says Remove
  pause under the pointer** e4814938: Built by hand in the dev session.
- **The board keeps the week's chart in Ghostty after it reloads itself** 86c9c192: Built by hand in the dev session.
- **SETTINGS: what each runner's sessions are shows whole or not at all, the same on the three lines** 99975133: Built
  by hand in the dev session.
- **A pause line's words after its name are a faded amber, not dim grey** bf7d88ac: Built by hand in the dev session.
- **The board knows Ghostty by GHOSTTY_RESOURCES_DIR where TERM_PROGRAM is missing: the week's chart is back** de1c8e93:
  Built by hand in the dev session.
- **A pause here takes its item and the ones after it out of the forecast: the other queues' lines come later**
  bb447479: Built by hand in the dev session.
- **Where Claude Code's daemon runs the session: block bars, and the week as one row, not a chart Claude Code cannot
  show** ee01290e: Built by hand in the dev session.
- **The placed pause line names the item it stops before: "the runner stops before 25", not "this item"** 23d341e0:
  Built by hand in the dev session.
- **Side-by-side pictures can still show a teammate's login, and real names in their built half.** *(M · bug)* 9b6e98c:
  neutral.py now swaps each login and name in PR Watch's authors.json for a gallery one (dora-ivy, Dora Ivy).
  side-by-side.py reads the words of the finished picture with the Mac's own text reading, headless, in tiles. It
  refuses the picture while either half shows a real word, and names the word and its half. --blur-built blurs the built
  half's words instead, then reads again, up to 3 times. ship.py runs the same check on each tests/looks picture a build
  adds or changes; a shot with no Mockup line is read whole. The tour's PAY- keys and ADR- numbers count as neutral. The
  tests use XYZ-1 as the real key, since API- is the gallery's own. 20 of the 58 pictures already in tests/looks show
  real words; each is checked when a build changes it. Live for the next build after the merge.
- **The name check finds a company word inside a longer name, such as a class name, in text and in pictures.** *(S ·
  bug)* 317fae2: A real word now counts whole or as one part of a CamelCase name: it starts at the name's start or at a
  capital after a small letter or a digit, and ends at the name's end or before a capital or a digit. So
  "InvoiceGradingConfig.java" and "nxtInvoice" are made neutral in a mockup's text and refused in a picture, and
  "borders" keeps its "orders". One shared pattern in neutral.py serves both the text swap and the picture check, and
  the Mac's own text reading finds the same words as Python. Live at once: the picture tools read it on their next run.
- **The watchdog and the tests job count lid-closed time as awake, so a slow suite looks stuck.** *(S · bug)* 8a61f2b:
  Dark wake now counts as sleep. At each look the watchdog asks pmset whether the Mac has a screen; with none, it adds
  that look's time awake (at most 5 min) to a new note, state/.mac-dark, and the sleep it notes in state/.mac-sleep is
  the clocks' plus that. So a suite slowed by a closed lid is no longer called stuck and gets no doctor, and the board's
  times awake leave dark wake out too. The tests job reads the same sleep, and now checks the rerun as it checks the
  full run: a rerun the Mac slept through over a minute does not count, and the suite runs again, so no bug is queued
  from it. Live at the runners' restart; the watchdog starts again on its new files by itself.
- **A tools item whose only clash with main is the board's version line settles it itself, instead of parking.** *(S ·
  behaviour)* 599dc3d: When a tools item's rebase on main stops only on the "version" line of the board's plugin.json,
  the runner now takes main's version, bumps it the way the item bumped its own (minor or patch), goes on with the
  rebase and checks the item as usual: main at 1.42.0 and an item that went 1.40.1 to 1.41.0 lands as 1.43.0. queue.log
  says it in one line. A clash in any other line or file still parks the item as before, and a parked reason now names
  pr-watch's own files too. Live at the runners' restart.
- **A push that waits for the network replays over main when main moved, instead of stopping the build lane.** 3e8a856:
  When a push waits for GitHub and main moves meanwhile, the item is now replayed over the new main, as on the first
  try, and pushed; before, the lane stopped once the network came back. Only a replay that cannot stops the runner, and
  the stop line now says "stopping: the push could not land" instead of "the item being tested failed". A queue change
  replayed once and replayed again moves only its own commit. Live at the runners' restart.
- **dev/specs/devboard.md no longer matches the app in 4 places.** *(S · docs)* 1b29d3c: The dev board's page now says
  what the board does today, in four places: /devboard names its session pr-watch-dev and the pane offers to take the
  name from another live session, with no pr-watch-dev-2; the status line shows only while the board is open or in
  pr-watch-dev; the installed PR Watch's own sessions are not on the board, and the sessions it lists come from the
  clone and the work folders; the local marketplace is in the clone's dev/ folder. The page's other words stay. Nothing
  waits: it is a docs page.
- **The In flight card's Build row shows its own build's times, never an older build's.** *(S · bug)* f6fbf7d: The Build
  row of an item handed to its check now takes only its own build's READY line and the start before it, both in its own
  lane: the READY that names its commit, or the last one before its check whose commit has the same subject (about 4 in
  10 checks are on a commit moved onto main after the READY, and a fix keeps the subject). The tools runner's and the
  bug runner's lines are never taken. With none, as on today's hand ship of c91d5a0, the row says "✓ ready" with no
  times and the card names the item shipped, not the build before it. Board 1.45.1; the board reloads by itself.
- **The usage gate keeps a share of the week for the maintainer, whatever else is set.** *(S · behaviour)* fb5695e:
  gate.json's new "keep" is the share of the week kept for your own work. A build now waits while the week used, the
  running builds and its own cost are over 100 % less it. This comes before every other rule: with the Gate switch off,
  in budget mode, with today's override and in the week's last 12 h too. Its wait line says "79 % of the week is used;
  20 % is kept for your own work". The dev board's Usage card has a keep row under the gate's rows in both modes, with
  its own box and switch (off keeps the number), saying "builds stop at 80 % of the week" and "they wait now" once past
  it. Both charts draw that line in thin red. The board keeps "keep" when another box writes gate.json; board 1.46.0,
  live as it reloads. Waits: gate.json on this Mac has no "keep" yet, since a build may not touch the live state; the
  keep row's switch turns it on at 20.
- **An inbox item whose first line begins with "- **" is queued, its "- " dropped, instead of refused.** *(S ·
  behaviour)* 31f8433: An inbox item written as a queue line ("- **title** ...") is now queued with its "- " dropped,
  where before it was refused with "its first line does not begin with its bold title", as four approved tools items
  were on 2026-10-15 at 11:07. queue-add.py takes such an item too, and the dev board lists it at its place in the queue
  (board 1.46.1). Live at the runners' restart; the board reloads by itself.
- **An inbox item whose first line begins with "-** 05a28f0: Built first in 31f8433, but the runner could not put it
  under Done: it cut the item's title at its own "- **", so the item stayed first in the Queue and was started again. A
  bold title now ends only at a ** that follows no space, as in Markdown, and the runners and the dev board read it the
  same way (board 1.46.2), so a title may hold "- **". This build takes the item out of the Queue itself and gives its
  Done line its whole title, since the runner closing it still reads the old way. Live at the runners' restart; the
  board reloads by itself.
- **The tests job gets a Pause button, as each runner has.** *(S · feature)* 4aecb87: The Tests job card has a Pause
  button beside its title, and Resume once you press it. Pause runs run-queue.sh pause tests: it writes
  state/PAUSED-tests, ends the suite running now and starts no new one until Resume. At Resume the job tests the newest
  release, which covers the ones in between. The card says "Paused by you since 03:18 · tests the newest release at
  Resume", on two lines in the narrow side column. The card's title words are shorter now ("the full suite", "waits for
  a release"), so they fit beside the button. The watchdog leaves the paused job alone and does not start it again. The
  top line's Pause works as before: a running suite finishes. Start clears this Pause too. The board shows it at once;
  the runner side is live at the runners' restart.
- **The queues' pause line says when builds start to wait as well as when they go on: "builds pause here from ≈ 02:15 ·
  go on ≈ 03:40".** *(S · polish)* 3b0fa84: Each queue's yellow pause line on the dev board now reads "builds pause here
  from ≈ 02:10 · go on ≈ Tue 03:20". The from time is when the zig-zag first meets the pause line, worked out by the
  same function as the Day view's time, so the two always agree; it says its day when it is not today. While builds wait
  now it reads "builds wait now · go on ≈ …". The from time is left out when the zig-zag never meets the line or meets
  it only after builds go on, and in budget mode. On a narrow card the from time goes first, so the go-on time stays.
  Usage's sentence is unchanged. The board reloads by itself.
- **The tests job runs only the tests a release's changes cover, the full suite once a night, and reruns its failures 4
  at a time.** *(M · behaviour)* bc6e142: Each new release now runs only the tests of the files changed since the last
  release tested, as PR Watch's tests/changed.py maps them: every test when a file maps to none or git cannot tell,
  never the README picture test, never a test file the release deleted, nothing when no test covers the files. Once a
  night, from 02:00, the full suite runs with the pictures in it, on a new release or on the newest one when none came.
  The failed tests rerun 4 at a time; those that pass then still go to flaky.log. A release whose failures wait for a
  newer release's run keeps the newer run counting its files from before it, so those tests run again. The Tests job
  card's title line says which kind ran ("changed: 212 tests", "nightly: full suite"), a changed run shows no full-suite
  estimate or bar, and /progress says the same; bug and flaky items no longer say "the full suite" or "alone". Live at
  the runners' restart; the board reloads by itself.
- **Each runner plans on Opus and builds on Sonnet: a plan session writes the plan, the build follows it, a failed build
  gets one retry on Opus.** *(L · behaviour)* 647a17d: Every runner now has a plan line (Opus) and a build line
  (Sonnet), each with its model and effort, the effort "by size" (S medium, else high). An item of size M or larger gets
  a plan session first (runner/prompt-plan.md); the build follows the plan, test first, and a build that finds the plan
  wrong gets one more plan and one more build. An S item has no plan session. A build or fix that fails (or leaves its
  check failing) gets one more session on Opus, high, in a clean folder, then today's path; none when it ran on Opus
  already. The review of an M, L or XL item runs on Opus, high. The dev board's SETTINGS card shows two lines a runner
  (an old settings file reads in the new shape), Watch names the stage, and an item's cost adds its plan and failed
  builds. The runners take it at their restart; the board reloads by itself. After a week: cost, time, parks and stops
  against the week before, told in %.
- **The tests job stopped at 03:08 and nothing started it again: v1.172.9 and v1.172.10 have no full test run.** *(S ·
  bug)* ae5973e: The watchdog now starts the tests job whenever its session is gone, whether it saw it running or not
  and whatever tests-job.json says, and says so in queue.log; a restart (and its wait) starts it too, unless you turned
  it off with stop-tests. New run-queue.sh start-tests. On the board, a Tests job card that does not run has a Start
  button in place of Pause, no command to type (board 1.49.1, live at the board's reload; the runner side at the
  runners' restart).
- **A build on Haiku, or on Sonnet at medium or low, gets Anthropic's keep-working and real-check paragraphs.** *(S ·
  behaviour)* d22a2de: A build or fix session on Haiku at any effort, or on Sonnet at medium or low, now ends its prompt
  with Anthropic's keep-working and real-check paragraphs, word for word from the spec. Sonnet at xhigh or max gets the
  stop-and-report line instead; Opus and Sonnet at high get nothing. Live at the runners' restart.
- **The TEST FIRST note tells a move-out to test once, after the move, as runner/prompt.md already does.** *(S · bug)*
  c079f22: The TEST FIRST note now tells a move-out to run its covering tests once, after the move, and to run a failing
  one again alone on the base commit. The old 'before and after' is gone. Live at the runners' restart.
- **Commits to dev/ get the personal and company strings check that PR Watch's tests run.** *(S · bug)* 7df6af8: The
  check's pattern and exemptions now live in one script, tests/strings.sh, which tests/run.sh calls as before. The
  tools' check (devboard/check.sh) has a new "strings" part that runs it, and a pre-commit hook
  (dev/git-hooks/pre-commit, set by dev/setup.sh githooks) runs it on the staged files of every commit, notes and memory
  too; a refused commit names the file and the line. Live at the runners' restart; the hook is live in a clone after
  setup.sh githooks has run (already set where core.hooksPath is dev/git-hooks).
- **A build whose last line is the READY line in backticks counts as "no result line", and the runner stops.** *(S ·
  bug)* bc80873: The runner now reads a result line wrapped in backticks or ** as the result, so a build that ends with
  `READY ...` no longer stops it. Live at the runners' restart.
- **A push of only design documents (dev/specs/) is no Tools release on the Released card.** *(S · polish)* b8067c6: A
  push that changes only files under dev/specs/ no longer shows as a Tools line on the Released card, with no
  notification, as queue and notes pushes already did. Dev board 1.50.1, live at the board's reload.
- **The board's model lists show what /model shows: Default, Opus, Fable, Sonnet, Haiku, each with its version and its
  line.** *(M · feature)* 4cad333: Each runner's model dropdown, plan line and build line, now lists the five rows
  /model shows, in its order, each with its version and its line in dim words after the name; shut, it says "model: Opus
  · Opus 5.5". The version and line come from the newest session that ran on that name, then from Claude Code's own
  cache of /model, then from the board's own table. best, opusplan and the 1M rows are gone; a value set by hand still
  shows as it is. A list is never wider than the board: a long line is cut with …. The board reloads by itself (version
  1.51.0); the PR Watch app's list waits for its own item.
- **A runner builds on main when main has moved past the item it last shipped, never on a stale list.** *(S · bug)*
  7118637: Before each pass, a base that is already on origin/main (its item shipped) gives way to main's head, so the
  runner reads main's list and no longer starts an item that is gone. A base still shipping stays the next base as
  before. Both runners (queue and bugs). Live at the runners' restart.
- **The Errors card follows a queued bug to its end when it lands by hand or from the cloud: "fixed in v1.175.0" or
  "dropped", never "queued" for good.** *(S · bug)* e0f2010: An Errors line for a bug that landed outside the bug runner
  now ends too: a commit on main with the item's title says "fixed in vX" (or "fixed, not released yet"), a hand WORK.md
  commit that says "dropped" with the title start says "dropped". Read once per refresh from git log; a title still in
  WORK.md stays queued. The board reloads by itself; the Python errorstore follow() is not changed.
- **dev/README.md still says NOW card: each runner's state is a line, no buttons; it is Each runner's line in NOW ends
  with Pause (Resume) and Session, as its In flight card since v1.177.3.** *(S · docs)* 5a6adb9: README now says each
  runner's line in the NOW card ends with Pause (Resume) and Session, as its In flight card does since v1.177.3; the
  others and the watchdog have none. Docs only; nothing changes on screen.
- **The board's SETTINGS card is one table: column heads once, one line per stage, switches as ○ off / ● on.** *(S ·
  polish)* aa903a2: The SETTINGS card is now one table. MODEL, EFFORT, WORKFLOWS and CLOUD are named once under the
  title. Each runner is a bold colored line with what it runs in grey, then a plan line and a build line, each value
  under its head, no line wrapped (widest 79 columns). The model reads "Sonnet 5.5", the effort "by size: S medium, else
  high". Workflows and Cloud show for all three runners as grey ○ off or green ● on; a press flips them. Under 79
  columns the heads go and each line's controls stack under its name. Board 1.51.2; the board reloads by itself.
- **The dev board's check passes on Linux, so a cloud build can judge its own work.** *(M · behaviour)* 330cae7: The
  board's check, devboard/check.sh, now passes on Linux as well as on the Mac. A clone with no Claude Code types uses
  the repo's copy (devboard/plugin-types/) and says so. Where lsof is missing, the stale-lock check and the leftovers
  check read /proc. The sleep clock, the picture's dpi (no sips) and a few tests that depended on the Mac or on root or
  on a long temp path are fixed. The cloud prompt no longer says to ignore failures. Nothing changes on the Mac; the
  runners pick it up at their restart.
- **The app's queue and bug runners can build their items in a cloud session, each by its own switch, off by default.**
  *(M · feature)* ad59b25: With a runner's cloud switch on (Settings card, off by default), the queue and bug runners
  start `claude --cloud` for the item, wait up to 3 h for its branch cloud/<slug>, move it onto the item before it and
  ship it as they ship a local build; a cloud session that parks parks the item, and no session, no branch or a branch
  git cannot take means the item builds here as before. A cloud build is not held by the usage gate. The maintainer sees
  the lines in queue.log; live at the app runners' restart. Not tried for real from these lanes yet.
- **A paused build's In flight card stops its clock: "paused · 22 min built", not "building · 1178 min".** *(S · bug)*
  ccb8ad0: The tools card of a paused build now stops its clock at the pause and says "paused · 22 min built" in amber;
  its Build row shows the same minutes. Resume adds the held time to the build's record (held), so the count goes on
  from there and adds only the time since. The queue and bug cards already count the running session, which a pause
  ends. Live at once for the board (it reloads by itself); the Resume part is live at the runners' restart.
- **Every dev board card is one Card that owns its title line and its fold; folded, the title line says the card's
  status.** *(M · feature)* 5bd1c23: Every card on the dev board is now drawn by one Card (hooks/ui/Card.tsx), which
  draws the ▾/▸ title line and hides the body while folded. Folded, the title line says what the card holds: a queue "1
  building · next: …", Errors "2 handled today · 1 in progress", a lane its running stage, Usage the week's % and pace,
  Sessions "2 busy · 1 idle". Open, the title line has no status; a dim line under it (or the card's first body line)
  says it. ▲ ▼, Clear done and Mark all as seen go while folded; Pause, Watch, Log and the rows dropdown stay. Released
  gains a line under its title. Folded, a paused tools build says paused and its minutes built. Live at the board's next
  reload; version 1.52.0.
- **A lane's queue tree left with changes never stops its inbox in silence.** *(S · bug)* 02bbc61: The bug and feature
  runners' queue folder is now forced clean at each pass (checkout -f, then reset --hard), so a WORK.md left changed no
  longer blocks the next inbox. A failure there says "inbox not applied: <git's words>" in queue.log once, and a queue
  commit the strings hook refuses says "queue change refused: <its lines>" once. queue-add.py (which the tests job and
  the errors loop use) read its strings from tests/run.sh, where they no longer are, so it scrubbed nothing; it now
  reads tests/strings.sh and writes a home path as ~ and a team repo as "team-repo". Live at the runners' restart.
- **The watchdog sends no doctor while every Claude session is silent at once.** *(S · bug)* 9ca1b3c: When no Claude
  session's transcript was written since the stuck stage or session went quiet, the watchdog says "Claude is not
  answering, waiting" once in queue.log and sends no doctor; when some session moves again and the one is still silent,
  it gets its doctor as before. Live at the runners' restart.
- **The Errors card closes a queued bug that shipped under another title or was dropped by hand.** *(S · bug)* c174055:
  An Errors line for a queued bug is now followed by its error record, not only its title: a commit on main whose
  message names the record ("Error 1247a2c96ec2") ends it "fixed in vX" under any title, and a queued bug gone from
  main's WORK.md and the inboxes, by title and by record, says "dropped". The three stuck lines end by themselves at the
  board's next read: the merge-tree one "fixed in v1.174.6", the two rtk ones "dropped". From now on queue-add.py writes
  "Error record: <id>" into an item the triage queues, and the build prompt asks its commit to name it. The board
  reloads by itself; the build prompt is live at the runners' restart. The Python errorstore follow() (errorwatch.py
  --list and --clear) is not changed.
- **A build waiting to go live says why it waits now: once the clone has the build, its Live line says "goes live at the
  runner's next look", not the old reason.** *(S · bug)* f7b972d: The Dev tools In flight card checks the clone itself
  when the build is live with a clone wait: once the clone's main holds what GitHub's main has, the Live line says "goes
  live at the runner's next look" and the title line "waits for the runner". The runner's own note still wins once it
  writes one. The board reloads by itself.
- **The queues are groomed each time an item is added: Queue and Bugs together, the tools' queue only when a tool item
  is added.** *(M · behaviour)* 1a0eecc: A groom session now starts after each add instead of once a day. A pass that
  adds items to the Queue or Bugs starts one session over the Queue, the Bugs and Waiting (the feature and bug runners
  share one at a time); an add to the tools' work.md starts one over the tools' queue only. The session reads the new
  items first, checks every item against the decisions, drops what it proves shipped or duplicated and asks about the
  rest, naming the decision or the other item. queue.log says what started it ("groom: 2 added to Bugs"). A removal or a
  reorder starts none, and a session cut by the usage limit is tried again at the next pass. Live at the runners'
  restart; the dev board reloads by itself.
- **Builds may use: one dropdown holds every usage control, each choice in plain words with what it does now.** *(L ·
  feature)* b099993: The Usage card's gate switch, mode dropdown, resume row and keep row are now one row, "Builds may
  use [choice ▾]", with six choices: the whole week, all but my work days (8 % kept for each work day left), all but a
  fixed share (20 % kept), up to the calendar (the pause line, with its second box for where builds go on), their own
  budget, and their own rate (a speed limit: the builds' line starts each day at their use and climbs 5 % a day). Each
  menu row says what it does now; under the row sits the choice's box and one line of where builds stop or pause.
  gate.json gets "mode", "keep_day" and "rate"; every number stays when the choice changes, and an older gate.json maps
  once (budget set: budget; switch on: calendar; keep on: share; else whole). The board reloads by itself; usage.py
  reads the new mode at the next build ask. The resume line's switch is gone: the board's first write turns the resume
  line on. The "no pause from" line shows only where the last 12 h lift the gate.
- **Builds may use: an "auto" choice learns your work day and spreads the rest evenly to the reset.** *(M · feature)*
  9e4e4e7: "Builds may use" has a new first choice, auto, with no number box. It learns your average work day (Mon-Fri,
  the last 4 weeks, your own sessions and PR Watch's, never the runners'; once a day, kept in usage/usage-workday.json),
  keeps that for each work day left, and gives the builds the rest on an even line to the reset. Builds wait above the
  line, with no override and no last-12-h exemption; with nothing left the gate says "builds wait until Mon 08:00". The
  menu row reads "auto · keeps your 7.6 % a work day, the rest evenly"; the card says what stays yours and what builds
  get. The board reloads by itself; the gate changes are live at the runners' restart. Waits: the week chart's
  next-build time does not count the kept share yet, and a runner session with an old answer file counts as yours, so
  the average can come out high.
- **Spotlight never indexes the work folders: setup.sh keeps them in pr-watch-work.noindex, with pr-watch-work a link to
  it.** *(S · behaviour)* a4617a6: setup.sh makes the work folders in pr-watch-work.noindex with pr-watch-work a link to
  it, and moves a real pr-watch-work once, only with the runners stopped (else it says it moves at the next setup.sh),
  then repairs the worktrees. paths.py and world.mjs take the real path, so the link and the folder give the same
  answer. Live at the runners' restart. Waits: tests/run.sh's run folder under pr-watch-runs.noindex is in pr-watch
  itself, not dev/.
- **A paused runner takes its restart at once, and stays paused.** *(S · bug)* 8026a8f: A runner whose session a Pause
  had cut off waited for Resume without looking at its STOP file, so a restart waited on it for an hour; now its STOP
  ends that wait, the item stays queued, and restart-wait starts it again, still paused. Stop and Start no longer remove
  any Pause: only Resume ends one. Live at the runners' restart. One test still fails on main, the usage gate's auto
  test (queued).
- **The usage gate's auto test fails on main:
  test_auto_waits_over_its_line_and_says_until_the_reset_when_nothing_is_left.** *(S · bug)* 9213729: The usage tests'
  made-up reading is now stamped an hour ahead. The gate drops a reading older than 5 minutes and then lets every build
  through, so a test stalled that long (a loaded or sleeping Mac) failed the way the auto test did at 04:10. I could not
  make it fail at any hour, weekday or time zone, so this is the one way I found that gives that result. Nothing changes
  for the maintainer; the readers check passes.
- **Usage's week shows tenths: "18.9 % · 2.3 % ahead" and "calendar 16.6 %", so the three numbers add up.** *(S ·
  polish)* 06a60e4: The board's Usage card, its calm line, the progress words and usage.py's words (the plain run and
  the gate's note) now show the week used, the calendar and the gap with one decimal; the gap is the first minus the
  second, "on pace" under 0.1 %. The gate's decision is unchanged. In the narrowest card the names' column gives way so
  the pace stays, and the calendar line drops its reset time there. The board reloads by itself; usage.py is live at
  once.
- **Auto's builds' line climbs at an angle from 0, then turns parallel to the calendar; the pause line starts at 0 the
  same way; from Fri 17:00 builds have no limit.** *(M · behaviour)* 408044d: "Auto" is now a curve: the builds' line
  starts at 0, climbs 5 % a day and turns into the calendar less 5 % with a rounded corner; from Fri 17:00 (this Mac's
  time) to the reset it is 100 %, no limit. The calendar's pause line is a curve too: from 0 at twice the calendar's
  pace, turning into the calendar plus the points; the resume line follows it. Today's auto stays as "auto (daily)", and
  its line is kept in pieces: each recalculation (the day's start, or the learned work day changing) starts a piece from
  where the line stands, and the line before it never moves; the charts draw every piece. gate.json has six new numbers
  (start, under, pause_start, corner, free_day, free_hour), each a box on the board's card (auto five, the calendar two
  more); the week and day charts, the zig-zag and the go-on times follow the curves, one shared fixture checks Python
  and the board. The board reloads by itself (version 1.55.0); the gate's new look is live at the runners' next restart.
- **The dev board's mod stays out of PR Watch's own sessions: a fix or ticket session in a service repo never loads it
  or says "devboard: reloaded".** *(S · bug)* 9be9a8d: dev/setup.sh now links the board in the clone's own
  .claude/skills, not in ~/.claude, so only sessions in the clone load it; a fix or ticket session in a service repo no
  longer gets the board or its "devboard: reloaded" lines. Setup also removes the old link in ~/.claude and keeps the
  new one out of git. Live when dev/setup.sh board is run in the clone (the maintainer's Mac; sessions started after
  it). Not checked here: that Claude Code loads a board linked in a project's .claude/skills (no real session may run in
  this build).
- **The watchdog remembers the last trouble it handled by its line, not by a line count.** *(S · bug)* c77dad6: The
  watchdog now saves the handled line itself (its time and words) in state/.watchdog-seen-<lane> and looks on from just
  after it. A board change to how the lanes are split no longer makes an old failed release or stop look new. A count
  saved by an older watchdog is read once as before, then turned into a line. Live at the runners' restart.
- **The watchdog counts a suite's new test lines as life, so a slow suite that still moves is not called stuck.** *(S ·
  bug)* 31cb505: The stuck check, for the watchdog and the In flight card alike, now takes the time the running suite's
  report file was last written to as a sign of life, like a new line in queue.log. A slow suite that still prints test
  lines gets no doctor and no restart; one whose report stopped growing for three times its usual time still does. No
  report file found: it is judged by time as before. Live at the runners' restart; the board reloads by itself.
- **The tests job queues what fails when its run ends, even when a newer release is out.** *(S · bug)* ceb53cb: A tests
  run now queues its failures at its end whatever release is newest, and the next run counts its files from it. Before,
  a run that ended after a newer release came out queued nothing, so since 2026-10-20 no failure was queued. A test
  queued already is said, not queued again; a queued failure leaves like any item, built and moved to Done. Live at the
  tests job's next Stop and Start; README says so.
- **Each build queue picks by turns over size, S S S M M L, and an item waiting over 3 days goes next, so a large item
  never starves.** *(M · behaviour)* 4374ecf: Each list (the Queue, the Bugs and the tools' work.md) is now laid out by
  turns over size, S S S M M L, from a turn kept in state/queue-turns.json; a size with no item passes its turn on, XL
  takes L's, and inside a size it is bug, behaviour, feature, docs, polish, then the oldest. An item whose "Queued:"
  line is over 72 hours old goes right after the pinned ones, said once in queue.log ("waited 3 days: … goes next"). The
  runners move the turn on when they start an item (groom.py turn); the groom's queue.log line shows it ("groomed: turn
  M, 4 moved"). inbox-apply.py writes the "Queued:" line on each new item; queue-add.py places by the same turns; the
  tests job's special bug rank is gone. DECISIONS, the README and the queue-order note say the turns. Live at the
  runners' restart. Waits: the items already in PR Watch's WORK.md have no "Queued:" line yet, so they cannot jump; a
  new tools item queues that one-off stamp from git, to run on a fresh main. Known gap: the "no progress twice" stop
  counts the same item in a row, and the turn now moves after each start.
- **The flow watch: every 10 min a script reads PR Watch's move log and tells the dev session in one line each ticket or
  PR that moved wrong, stayed too long, or missed its next step.** *(L · feature)* 9970d1d: The watchdog now reads PR
  Watch's move log (state-machine.log) and its tables (`pr-watch-ctl.sh states --json`) every 10 min and tells the dev
  session pr-watch-dev one line per new signal, once: a move with no row, a key past its state's time limit, an expected
  next step that did not come in its time (the Mac's sleep is not counted). The open signals are in state/flow.json; a
  session that cannot be reached leaves them unsaid for the next look; no AI runs for a quiet look; nothing on the dev
  board. Signal 1 works on today's log; signals 2 and 3 go live when PR Watch prints the tables (the app item "Every
  ticket and PR move is one line in state-machine.log, and each state has a time limit and an expected next step in its
  table"; the contract it must print is in specs/watchdog.md), and until then the day's first line says "Flow: time
  limits from PR Watch's next release". Live at the watchdog's restart (it restarts by itself on new files).
- **The tools In flight card says plainly when its check failed and a fix session is on it: since when, and for how
  long.** *(S · bug)* d3972d7: While a fix session works on a failed check, the tools In flight card's status line now
  reads "Check failed 23:05 (tests) · a fix session fixes it · 1 h 12 m", counted from the failure, not from the first
  check; a type check failure says "type check". The runner writes the failure (what and when) into the flight record
  with each fix session; when the check passes again the line goes back to "checking since …". The README's In flight
  paragraph says it. The board reloads by itself; the runner change is live at the runners' restart.
- **The dev runners hold while a ticket session waits for the Mac: no new item, step or test run starts, and the tests
  job's running suite stops and runs again after.** *(M · bug)* 4dab153: While PR Watch's `mac-waits` lists a ticket
  session, the feature, bug and tools runners start no item, no Claude session, no check and no release, and the tests
  job starts no run; steps under way finish. queue.log says once "holds: API-4817 waits for the Mac since 13:17", then
  "goes on: no ticket waits"; polled every 10 s. The tests job's running suite is stopped (its group gets TERM, KILL
  after 10 s) and runs again after, with no bug items and no tested tag; a builder's module run is left alone. The
  watchdog counts a hold as no hang, and the dev board's runner rows say "holds: ..." (board 1.56.2, reloads by itself).
  A PR Watch without the word counts as no wait, said once. Live at the runners' restart.
- **A rebase session's finished rebase is replayed again when main moved while it ran, instead of stopping the lane.**
  *(S · bug)* 30a697f: A rebase session's finished rebase is now checked against the main it was given, not the main of
  now. If main moved while it ran, the push replays it over the new main (up to 3 times) and pushes, instead of stopping
  the lane with 'rebase by hand'. Live at the runners' restart.
- **queue.log's "M units since" counts every Claude session on the Mac, not the session it is printed for.** *(S · bug)*
  367a23b: queue.log's cost on each session line is now that session's own: its transcript and its agents' logs, found
  by the session id the runner already has (usage.py --session), not by time, so runners working at the same time no
  longer add into each other's figure. A session with no id prints 0. usage.py --since stays for all use. The dev
  board's readers and buildcost.py already read own transcripts, so they match this figure. Live at the runners'
  restart; the board reloads by itself.
- **The items already in PR Watch's WORK.md (Queue, Bugs) get their "Queued:" line once, from git, so the 3-day jump
  counts them too.** *(S · behaviour)* 3e58f62: The sort the runners run at every apply now gives each item of PR
  Watch's WORK.md that has no "Queued:" line the time its title first came into WORK.md, read from git
  (runner/gitstamp.py, called by groom.py). The 49 items there today get theirs in about 5 seconds, in the runner's own
  queue commit, "WORK.md: ... Queued stamps from git: N", each one named in queue.log ("groomed: stamped from git:
  <title>"). A clash with another queue commit is redone at the next pass, and after that the step has nothing left to
  do. Items queued over 3 days ago then jump to the top as the rule says. The tools' work.md is left alone: all its
  items already had a stamp. The commit count no longer mistakes an arrow in a title for a move. Live at the runners'
  restart.
- **usage.py's series gives PR Watch's use and your sessions' as a course over the week, like the builds', so the board
  can say each one's use today and on any day.** *(S · feature)* eae86fb: usage.py --series now gives "prwatch" as a
  course at the same x as the week's and the builds', not one number; its last point is the old total, and your sessions
  are the week less builds less PR Watch at each point. Nothing new on disk. The board's reader takes the course or an
  older number, and the Usage card takes the last point; board 1.56.4, live at the board's reload.
- **The runners go back to the subscription by themselves when the API credit runs out.** *(S · bug)* 2aeaa66: When the
  API credit is used up, the first session that is refused takes state/api-key.on off, queue.log says once "API credit
  used up: back on the subscription", pr-watch-dev is told the same line, and that session goes on at once on the
  subscription (the same session, or a fresh build when none started); nothing is parked or stopped, no cut is counted.
  A second runner refused after that says nothing more. The NOW card's title line on the dev board says "on the API
  credit" or "on the subscription". Live at the runners' restart; the board reloads by itself.
- **A tests runner works the failing tests from its own queue, in parallel with the feature, bug and tools runners.** *(L · feature)* d58317ba: built by the tools runner on 2026-10-22, parked at 10:34 when the API credit ran out during its fix sessions; fixed (three tests still named the Bugs queue) and landed by hand on 2026-10-22
- **A credit end never costs an Opus retry, a fix session or a park: the plan, ship and tools-land paths treat it as
  "again".** *(S · bug)* 7cee5b1: When the API credit runs out in a plan, a tools fix or an app fix session, the runners
  no longer start a second session on Opus, no longer move the work to a stopped/ branch and no longer park the item. A
  plan that ends on the credit goes back to the lane like a usage limit; a fix session waits 30 min and the check runs
  again. Live at the runners' restart.
- **The clone never falls behind main for your notes: the tools runner commits dev/memory and dev/notes itself, and a
  self-update that waits shows on the board and is told to pr-watch-dev.** *(S · bug)* e388c82: When the clone is behind
  main, the tools runner now commits the clone's edits under dev/memory and dev/notes itself (one commit, "Memory and
  notes, from the clone", only those folders), pushes it under the ship lock and then takes main; a file main changed
  meanwhile is left as it was and becomes the wait's reason. Any other wait is written to state/live-wait.json, shown in
  amber on the board's NOW card ("Clone waits: <why> · N behind · since 14:23") and told once to pr-watch-dev for each
  new reason. Live at the runners' restart; the board reloads by itself.
- **The queue is a folder of item files, one file per item in dev/queue/<lane>/: adding one never clashes with a runner,
  and the inbox and the queue lists go.** 623f100: The board and /progress now read each lane's queue from the item
  files of dev/queue/<lane>/ (app, bugs, tests, tools), one file per item, in groom.py's order (a TypeScript port,
  checked against groom.py by a parity test); a lane whose folder has no item file is read from its list, as before.
  Nothing changes on the board yet: there is no folder until part 2 (the switch: the folder, queue-add, the migration,
  the runners pick and move files). Live at once; the board reloads by itself. work.md's item is now parts 2 and 3.
- **The queue is a folder of item files, parts 2 and 3: the switch to dev/queue/<lane>/, then the inbox and the lists
  removed.** c58b4de: Part 2 of 4, the tools lane. The dev tools' queue is now one file per item in dev/queue/tools/,
  the worktree of a branch of its own, `queue` (ignored by main), so adding an item never moves main. `queue-add.py
  --lane tools` writes the file and pushes it on `queue`; another lane than app, bugs, tools, tests is refused. At its
  first start after this the tools runner moves work.md's Queue and the tools' inbox into files once
  (`queue-migrate.py`, counts in queue.log), then takes the Queue out of work.md. It picks the first file by the queue
  rule, moves a landed item's file to done/tools/, replaces the file of an item built in parts, and deletes the file of
  a parked item after its text is under Waiting; a groom's drop deletes the file; the doctors, the docs sweep and the
  groom prompts use `queue-add.py --lane tools`. The `queue` worktree sits inside the clone's dev/, so core.hooksPath
  does not resolve there and no commit hook runs (queue-add.py scrubs itself); ../pr-watch-queue would work as well and
  is not needed. Live at the runners' restart; the app, bugs and tests lanes switch in part 3.
- **A doctor's fix for a failed release ships before the release is cut again** *(S · bug)* fcf01f8: When a release
  doctor ends READY with a commit, the watchdog now pushes it (run-queue.sh push <sha>, which releases) instead of
  cutting main without it, and says "the doctor's <sha> pushed, cut again" in queue.log. With no commit it cuts again as
  before. Live at the runners' restart.
- **Releases are cut a few times a day, not per item: pushes stay per item, a release at most every 3 hours.** *(S ·
  behaviour)* ce5fa17: Part 1 of 2. A push to main now cuts a release only when the newest tag is 3 hours old; otherwise
  queue.log says "release waits: next at HH:MM". The watchdog cuts what is left once main has commits after a tag that
  is 3 hours old, so nothing finished waits overnight. run-queue.sh release and the doctor's cut still cut at once. Live
  at the runners' and the watchdog's restart. Waits: the suite check before the cut, a failed README picture not
  stopping a release, and no doctor for a release tagged since.
- **Releases are cut a few times a day, not per item: the check before the cut, the pictures, a release since made.**
  *(S · behaviour)* 58ece86: Before a cut the suite (no page tests) runs on main's head: red cuts nothing, queues each
  failure first for the tests runner and says "release waits: N tests to fix"; the watchdog's next try runs it again. A
  README picture that fails is logged and the release goes on (bin/release.sh). A failed release that is tagged on
  origin since starts no doctor and no cut ("since released"). Live at the runners' restart. Not built: the tests job
  still tests each release tag, not main.
- **A restart starts its wait again on the new files, and the tests runner is never held by the load (the load guard
  deleted).** *(S · bug)* 17c4a18: A restart that finds an earlier restart still waiting now ends that wait and starts a
  new one, so it runs the new files (the tests runner had been dropped by a wait on old files). The tests runner starts
  each item at once, whatever the Mac's load (the maintainer, 2026-10-22). The load guard is deleted: loadwait.ts and
  its test, the testfix.load setting, and the board's "Waiting: load" line; README, specs and the load-limits note say
  so. Live at the runners' restart; the board reloads by itself.
- **Items are short and tests go where a break would hurt.** *(S · behaviour)* a3be4c0: The prompts that write, plan or
  build items now say an item is about 10 lines (what you'll see, then the smallest build) and an XL is split into
  parts. The app builds test only pushes, merges, replies and state, none for looks; the tools builds test where a break
  stops a runner or loses work. New PR Watch code goes in bin/<feature>/, a loose file under 200 lines moves into its
  plugin, tests/architecture.json is never raised, and the groom asks about a queued item that does. Live at the
  runners' restart.
- **The tests job never queues a bug for a page test, and no build writes one.** *(S · behaviour)* 463d9ae: A release
  whose page tests fail queues no bug for them; queue.log says in one line "tests vX: page tests not queued: <tests>". A
  test_architecture ratchet failure is its own bug, "<file> grew past its limit in <tag>.": move the code into its
  plugin, never raise the limit. The build, plan, cloud and tests-runner prompts say: write no page test, fix none. The
  docs sweep already skipped dev/ pages. Live at the runners' restart.
- **The watchdog knows the release check's time, and the check says when it starts** *(S · bug)* 919a480: The release
  check now writes a queue.log line when its suite starts ("release check: the suite on <sha7>") and when its rerun
  starts. The watchdog takes a Release's usual time from those lines (the suite's time, 25 min with none yet), so a
  check as long as a suite is no longer sent a doctor. Live at the runners' restart; the board reloads by itself.
  Rebased by hand over the new-failures-only release check (1c82c30b): both kept.
- **A release check never runs the suite again on a commit it just found red** c69857f: The release keeps the last red
  check (commit, how many tests failed, time) in state/release-red.json. A second release try on the same commit now
  says "release waits: <sha7> already red at HH:MM, N tests to fix" and skips the suite; a new commit runs the check as
  before. Live at the runners' restart.
- **A Queue or Bugs item is released as soon as it is pushed; tests do not decide the release** *(S · behaviour)*
  c201247: A Queue or Bugs push is now released at once, with no suite before the cut (queue.log: "released vX.Y.Z"
  under "pushed"). A tests-runner push only pushes and goes out with the next release or the watchdog's cut. The release
  check, its red marker and its "release waits" lines are gone. The board's In flight shows "with the next release" and
  no time for a tests-runner item (board 1.59.2, reloads by itself); the runners take the rest at their restart. Not
  done: the ship lock's note naming the replayed sha.
- **A build that says it cannot reproduce a bug here, because the engine it needs is not on the runner, parks at once,
  with no Opus retry.** *(S · bug)* 4255b28: A bug build that ends "FAILED <title> · cannot check here: <why>" gets no
  second session on Opus. The bug lane parks the item at once with the why, under Waiting for the maintainer, and goes
  on with the next item. The build prompt names this ending. Live at the runners' restart.
- **NOW's Pause and Session sit right after each runner's %, last on the row, not at the card's right edge.** *(S ·
  polish)* d70a1a7: Each runner line on the Runners card's NOW now has its Pause (Resume) and Session two columns after
  its %, in the same column on every row, not at the card's right edge. The others and the watchdog line keep no
  buttons. The board reloads by itself (version 1.59.3).
- **The tests runner reruns an item's tests on main before any session, and one session fixes up to 5 items, each its
  own commit.** *(M · behaviour)* d4df08b: Before a session starts, the tests runner runs the first items' tests on
  main: when they all pass, queue.log says "passes on main <sha7>: done, no session" and the item leaves the queue with
  no build. Then one session takes the first item and the S items after it (up to 5, or every item of the first one's
  test file; never an M), planned as one and fixed one commit per item. At the ship, each item's tests run at the
  batch's head: a commit whose tests still fail is dropped from the push and its item parks alone, the rest push
  together. A batch of one is the old flow. Live at the runners' restart.
- **The board's SETTINGS card draws each runner in its own thin box, each value with its name, workflows and cloud as
  rows under a dotted line.** *(S · polish)* 9b286de: Each runner on the SETTINGS card is now a thin box with its name
  bold on the top border and what it runs in grey; inside, plan and build lines with a grey "model" and "effort" before
  each dropdown, a dotted rule, then workflows and cloud as their own yellow rows with their switch. The capital heads
  are gone; narrow boards keep the stacked layout. The board reloads by itself (v1.59.4).
- **The dev board groups its cards under one heading per lane: Features, Bugs, Tests, Tools, each in four parts, In
  flight, Queue, Done, Parked; the top group, with Sessions and Released in it, has no heading.** *(L · behaviour)*
  981dc13: The board is one column now: the top group first with no heading (Usage, Waiting, Sessions, Released), then
  four headings, Features, Bugs, Tests and Tools, each over its In flight and its Queue. A heading says its runner's
  state and what waits ("● building · 3 waiting"; stopped, not running or paused when it is); a click folds the lane,
  the Tools lane is folded at first. The Tests job card is gone: the Tests heading says the last run ("last run v1.72.3
  · 2 failing · 1 queued") and holds its Start, Pause and Log; the Dev tools fold is the Tools lane. The board reloads
  by itself (version 1.60.0). Done and Parked in every lane wait for parts 2 and 3.
- **The dev board groups its cards under one heading per lane: Features, Bugs, Tests, Tools, each in four parts, In
  flight, Queue, Done, Parked; the top group, with Sessions and Released in it, has no heading.** *(L · behaviour)*
  fd52ecb: Features, Bugs and Tests now each have a Done card under their Queue, as Tools had: the items that lane put
  live since its Mark all seen was last pressed (never pressed: today's), newest first, "10-24 15:30 title commit", kept
  past midnight until pressed. Mark all seen sits on the card's title line and shows folded too; pressed, the card goes
  at once. An empty Done is not drawn, and every lane heading ends with "N done", 0 too (Tools: waiting · done ·
  parked). A lane's items are the commits its own "pushed <sha> to main" lines name, each live at the next release; a
  press keeps the newest release shown, so a release cut during the press still counts. The board reloads by itself.
  Part 3 (Parked, Park, Unpark) waits.
- **The dev board's Settings has an API credit switch: one line at its foot, on or off for every runner, with the
  dollars spent on the key.** *(S · feature)* 0e3bcf9: The SETTINGS card ends with one line: API credit, a slim on/off
  switch and "$X spent of $200 · ends Nov 25 · then the subscription". A press runs the new `run-queue.sh api-credit
  on|off`, which puts or removes state/api-key.on, so touching the file by hand is over. Each keyed session's cost is
  added to state/api-credit.json (the limit and end date are editable there); when the fallback takes the switch off,
  the line says "used up at HH:MM: back on the subscription". The board reloads by itself (1.62.0); the count starts at
  the runners' restart.
- **The dev board groups its cards under one heading per lane: Features, Bugs, Tests, Tools, each in four parts, In
  flight, Queue, Done, Parked; the top group, with Sessions and Released in it, has no heading.** *(L · behaviour)*
  3d5a83d: Part 3, Parked in every lane: each lane ends with a Parked part ("10-24 09:12 title why", newest first; the
  runner's parks with their why, "parked by you" for a Park), an empty one not drawn, "N parked" on every heading, 0
  too. A hovered Parked row ends with [ Unpark ] (run-queue.sh unpark), a hovered queue row with [ Park ] (run-queue.sh
  park, tools: queuedir park); the row moves at once. Waiting on the side has no Parked row. A tools park now moves the
  item's file to dev/queue/parked/tools/ on the queue branch (main and work.md untouched); /progress still asks about
  it. A Park by title parks the item with that whole title, not an earlier one that starts the same. The board reloads
  by itself (v1.63.0); the runner parts are live at the runners' restart.
- **The dev board shows a runner that stopped because its queue is empty as done, not red and not STUCK.** *(S · bug)*
  bef8aa1: A runner whose queue ran out now shows as done: no red banner, no STUCK row, no red edge or toast; its card
  says "Done at 21:36: the queue is empty." in a muted tone. Any other stop stays red. Live at once: the board reloads
  by itself.
- **An item file left in the old tools inbox goes into the tools queue by itself, not unseen.** *(S · bug)* 0944108: At
  each pass, before the groom, the tools runner takes every item file in inbox/tools/ through queue-add --lane tools and
  moves it to inbox/tools/done/. A file queue-add refuses goes there as <name>.failed, its why in queue.log. Each file
  gets one queue.log line. Live at the tools runner's restart. README's queue-add paragraph says it.
- **The dev board's tools Done shows the items done since the queue became a folder: it reads the `queue` branch's
  "done:" commits too.** *(S · bug)* af2646f: Done in the tools part now also reads the `queue` branch (local and
  origin) for "done: <title> (<sha>)" commits, with main's older "work.md: … done" ones, newest first, each commit once.
  The board reloads by itself. Nothing waits.
- **Runner builds start without the SonarQube server: no docker pull per session, no macOS "node would like to access
  data from other apps" prompt.** *(S · bug)* 135d3cb: Every runner session (build, plan, groom, fix, doctor, triage)
  now starts with --strict-mcp-config and an --mcp-config of the user's own MCP servers minus SonarQube's, so no docker
  image is pulled and macOS stops asking for node. The IDE server stays. The maintainer's own sessions are unchanged.
  Live at the runners' restart.
- **A cut item is parked, never archived: the archive's cut items move to their lane's Parked, and the word "archive"
  goes.** *(M · behaviour)* afa4325: An item that is cut (the groom's drop, an inbox removal with a why, queue-remove,
  queuedir drop) now sits in its lane's Parked with "cut: <why>" and Unpark; a merged or replaced one leaves outright
  with one queue.log line, git on `queue` keeps its text. At its next start the tools runner sorts the old
  dev/queue/archive/ once (about 54 cut parked, 74 replaced or merged removed, then the folder is gone); the board's
  Parked now shows every lane's cut items (board reloads by itself). Still to do: queue an item that deletes the one-off
  sort (queue-unarchive) once archive/ is gone.
- **A plugin's failing test is queued and checked under its full name, so its fix is not parked for a test that does not
  exist.** *(S · bug)* e93e59a: The tests job kept only the last part of a plugin's test name (reviews.test_api...), so
  its item check ran a name that does not exist and parked the fix. The name now keeps the plugin's tests folder
  (reviews.tests.test_api...). A test covers it. The parked reviews item and the queued plugin items still need their
  names changed by hand. Board 1.64.1, reloads by itself.
- **Each release is scanned by SonarQube right after it ships; a new reliability or security issue becomes a bug item,
  maintainability is only counted.** *(M · behaviour)* 3724984: After each tests job run, passed or failed, origin/main
  is scanned once (sonar-rescan.sh --quiet; the same main is never scanned twice, and a waiting ticket session skips
  it). The first scan only sets the baseline in state/sonar-seen.json; later each new reliability or security issue
  becomes one bug item (the tools queue for files in dev/, else the bugs), its key kept for good. Docker or the server
  down is one queue.log line, never a stop. The Tests heading on the dev board says "SonarQube: 3 new queued, 412
  maintainability" or "skipped, Docker down" (board 1.65.0, reloads by itself); dev/setup.sh sonar links the CLI and
  prints what is left by hand; README has the SonarQube section. Live at the tests job's next start on the new files.
- **A park writes its WORK.md change on the newest main, after it holds the ship lock, so its push never fails because
  main moved.** *(S · bug)* 5170cf6: A park now takes the ship lock first, then fetches main and writes its WORK.md
  change on it, so a long wait for the lock no longer leaves an old main and a refused push. The lock is let go on every
  way out. Live at the runners' restart.
- **The watchdog takes a build for stuck in the hour the clock goes back.** *(S · bug)* 49d2663: A time without a zone
  (a queue.log line, a session's step) that falls in the hour the clock goes back is now read as the later of its two
  readings, unless that one is still ahead of now. A build started at 03:24 and read at 03:26 winter time now ran 2 min,
  not 1 h 2 min. Live at the runners' restart; the board reloads by itself (1.65.1).
- **A doctor's "not stuck" still restarts the runner and throws away a healthy build.** *(S · bug)* 2e06982: The
  watchdog no longer restarts a lane when its doctor ended no process and said the build is not stuck: it forgets the
  key and the next look decides. A new test covers it. Live at the watchdog's next start.
- **The week reads 100 % at the limit; this Mac's use is added only when it is billed to the subscription.** *(S · bug)*
  a294b28: At 100 % the week now stays 100 %: this Mac's use since is no longer added, as the tenths or after a reading,
  because at the limit everything runs on the API credit, which never counts toward the week. Below 100 % nothing
  changes (37 % and 0.4 % still reads 37.4 %). The code cannot tell a session's billing yet, so the cut is by the limit
  itself. Live at the runners' restart.
- **Every build checks its own changes with SonarQube before handover and fixes the issues it added.** *(M · behaviour)*
  5e6f723: Part 1 of 2. New `run-queue.sh sonar-check <worktree>`: it scans only the code files the build changed into a
  throwaway SonarQube project (3 minute limit, deleted after), prints one line per issue that is not open on main, and a
  last line `Sonar: clean`, `Sonar: N new`, `Sonar: clean (no code)` or `Sonar: skipped, <why>`. It always exits 0, so
  Docker or the server down never stops a build. sonar-rescan.sh got `--project`, `--dir` and `--only`, and now stops
  its container and revokes its token when killed. The build and tools prompts run the check before the commit, fix what
  it lists in two rounds at most, and end the commit message with a `Sonar:` line. Live at the runners' restart. Part 2
  stays queued: the board's "Sonar:" word on the Done row and the release scan marking named false positives won't-fix.
- **Every build checks its own changes with SonarQube before handover and fixes the issues it added, part 2: the board
  and the release scan.** *(M · behaviour)* fb6ab71: The release scan now reads the commit messages since its last scan.
  A false positive a build names ("Sonar false positive: <rule> <file>:<line>, <why>") is marked false positive on the
  server, with the reason as a comment, and is never queued as a bug; if the server refuses, the issue is queued as
  before. Live at the tests job's restart. The board's "Sonar:" word waits as part 3 (a mockup first). Sonar: skipped,
  SonarQube not running
- **A failing fix in a tests batch parks alone; the batch's other fixes go back to the queue.** *(S · bug)* 25be2d0:
  When a failing fix cannot be dropped from a tests batch, or a kept fix fails once the dropped one is gone, only that
  fix parks and nothing is pushed. The batch's other items stay in the queue and build again, alone or in the next
  batch. A batch that cannot be checked out, or a commit no item names, still parks whole. Live at the runners' restart.
  Sonar: skipped, SonarQube not running
- **While the tests job runs, the Tests lane says so: its heading drops "idle", and In flight shows the run with its
  minutes and its bar.** *(S · bug)* a498e38: While the tests job runs and the tests fix runner does not build, the
  Tests heading says "testing v1.72.3" in place of "idle", and the In flight card shows "Testing v1.72.3 · 24 of ~63
  min" with the bar under it for a full suite, then "No fix builds meanwhile."; the lone "running" and "Nothing builds
  or ships now." lines go. A fix building and the job running: the fix first, then the run and its bar. Live at the
  board's next reload (version 1.65.2). Sonar: skipped, SonarQube not running
- **A look build takes no screenshot and no side-by-side picture; the maintainer checks the look in the app.** *(S ·
  behaviour)* 98af1bb: A look build now copies the mockup's CSS values and shoots nothing: prompt.md's shot step and the
  review's picture rule are gone, and ship-docs no longer refuses a mockup item that has no tests/looks/ picture. Old
  pictures stay in tests/looks/, and the real-words check still reads any a build changes. Live at the next build
  session after the merge. Sonar: skipped, SonarQube not running
- **Every build checks its own changes with SonarQube before handover and fixes the issues it added, part 3: the board
  shows the "Sonar:" word.** *(S · behaviour)* 814d2da: A Done row on the board now shows its build commit's "Sonar:"
  word before the commit: "Sonar: clean", "Sonar: 2 fixed" or "Sonar: skipped". A commit without the word shows none. It
  covers the tools' Done and the Features, Bugs and Tests Done. Live as the board reloads (version 1.65.3). The reader
  has a test with a made-up git show. Sonar: skipped, SonarQube not running
- **Every cut line on the dev board shows its whole text on hover, as a queue item does; Notifications cut too.** *(M ·
  behaviour)* c14c0b7: Every line the board cuts with … now draws whole, wrapped under itself, while the pointer is on
  it, and cuts again when it leaves: In flight's title, Released's lines, Errors' lines and their → lines, the Queue's
  building row (no pause here and no [ Park ] on it), and Notifications, which now show one cut row each. It is one
  shared piece (a CutLine and the row hit layer, renamed from parkedhit.tsx to rowhit.tsx), not a copy for each card;
  Done, Parked and a queue's rows work as before. Dev board 1.66.0; the board reloads by itself. Sonar: skipped,
  SonarQube not running
- **Each runner picks its source, subscription, API credit or cloud, as a radio group on SETTINGS; the foot holds one
  master switch each for API credit and cloud; the credit line says only "$X spent · Billing ↗", cloud "Usage ↗"; no
  balance, no "of $200", no end date.** *(M · behaviour)* ff4e6da: Each runner's box on the dev board's SETTINGS card
  has a "source" radio (subscription, API credit, cloud; exactly one picked) in place of its "cloud" line, and the
  card's foot has two master switches: "API credit ● on $X spent · Billing ↗" and "cloud ○ off Usage ↗" (no balance, no
  "of $200", no end date; the links open the Console's billing page and claude.ai's usage page). A master switch off
  means no runner uses that source: each pick stays, shown dim with " · off for all: subscription", and its sessions run
  on the subscription. Only a runner on the API credit gets the key, and only it turns the API switch off when the
  credit runs out. NOW's title says "on the API credit" only while every running runner is on it. New commands
  `run-queue.sh source <runner> <subscription|api|cloud>` and `run-queue.sh cloud on|off`; `api-credit on|off` stays the
  API master switch. A lane without a pick reads as the API credit (cloud true from before reads as cloud). The board
  reloads by itself; the runners pick it up at their restart. README and specs follow; board plugin 1.67.0. Sonar:
  skipped, SonarQube not running
- **SETTINGS reads the same when the pane is narrow: each runner keeps its box with its name in the border, plan and
  build labels on the left, model and effort on two lines, lines wrap inside the box, never cut.** *(S · behaviour)*
  749e93a: Narrow, each runner keeps its box as wide as the card: name in the border, plan and build in yellow on the
  left, model and effort on two lines in one column, the dotted rule, source and workflows. The held note goes on its
  own line under the radio. The wide look is the same. Live when the board reloads (v1.67.1). Sonar: skipped, SonarQube
  not running
- **A queue's "the week runs out here" and "window resets" lines show only when its runner is on the subscription.** *(S
  · behaviour)* 1d1963e: A queue whose runner runs on the API credit or in the cloud no longer shows the week or window
  line, since the subscription does not hold it; its pause lines stay. A runner whose source switch is off counts as the
  subscription and keeps the lines. The board reloads by itself; board plugin 1.67.2. Sonar: skipped, SonarQube not
  running
- **The clone's own skills (ux-check, progress) live in dev/skills/, in git, linked from .claude/skills/ as the dev
  board is.** *(S · feature)* 6a595bb: ux-check and progress are now folders in dev/skills/, in git, with today's
  Words-step lines in ux-check. The progress skill calls dev/run-queue.sh by its path from the clone, and the ux-check
  examples say "Waits for you", so no personal strings are in git. dev/setup.sh's board step links each skill into the
  clone's .claude/skills/, as it links the board: a link already right is said so, a real folder of ux-check or progress
  moves into dev/skills/ when it has none there, any other real folder is left. A new Mac gets both from dev/setup.sh.
  Live at the next dev/setup.sh run here (the live .claude/skills folders become links then). Sonar: skipped, SonarQube
  not running
- **Each lane is one box, its name and counts in the top border, its four cards inside.** *(S · polish)* b964918: A lane
  on the dev board is now one round box. Its name and counts sit in the top border ("╭─ ▾ FEATURES ● building · … ─╮"),
  its In flight, Queue, Done and Parked cards inside, a blank line between lanes. A folded lane is its box's two border
  lines; a click on the border words folds it as before. Row text is 4 columns narrower inside the box. The board
  reloads by itself (version 1.67.3). Sonar: skipped, SonarQube not running
- **The Usage card shows the API credit's spending: a thin row of $ bars under the week chart, on its time axis, and one
  line with this week's $ and the total since the switch went on.** *(M · feature)* 8d0b3cf: The runner now keeps each
  keyed session's time and cost for 8 days in state/api-credit.json. The Usage card draws, under the week chart in
  Ghostty, a thin row of blue bars (one per hour, on the chart's own time axis), "$ an hour, tallest $2.10", and "API
  credit $12.40 this week · $40.10 since on · Billing ↗". On the one-row bar, a CREDIT row under USAGE shows one block a
  day, then the same words. With the switch off and nothing spent this week: no bars, no lines. Live at the runners'
  restart (they write the sessions); the board reloads by itself (1.68.0), and shows no bars until a keyed session has
  run. Sonar: skipped, SonarQube not running
- **A build's READY sha that is not a commit counts as a failed answer** *(S · bug)* 82ea5dc: Every session now checks
  the sha after its READY. A real commit stays. A made-up sha whose start is the folder's HEAD becomes HEAD, said in
  queue.log. Any other is a FAILED answer, so the runner builds again instead of parking items that have commits. Live
  at the runners' restart. Sonar: skipped, SonarQube not running
- **A tests runner batch runs each item's tests under the name that imports, and its park note names no home folder.**
  *(S · bug)* 21a7d3e: A test that does not import under its old name (plugin.test_x) is retried as plugin.tests.test_x;
  one that still does not import counts as not run, not as still failing. The park note names its log with ~ instead of
  the home folder. Live at the runners' restart. Sonar: skipped, SonarQube not running
- **A rebase session's READY sha is checked in its fix folder** *(S · bug)* 1f908e4: Every session now checks its READY
  sha against the fix and build folders' HEADs too, so a near-miss sha whose first 9 characters match the rebased
  commit in the fix folder uses that commit. Live at the runners' restart. Sonar: skipped, SonarQube not running
- **A shipped or done item is deleted, never parked.** *(S · bug)* 15499f6: Where a runner, the groom or the board cuts
  an item because it shipped, is done or its test passes on main, queuedir leaves it outright with one queue.log line
  and writes no file in dev/queue/parked/; a cut for any other reason (dropped, moot, duplicate) still parks as cut.
  Live at the runners' restart. Sonar: skipped, SonarQube not running
- **Before a build is pushed and released, it runs its changed files' tests (`tests/run.sh --changed`), leaving out
  parked page tests.** *(S · behaviour)* 7a91aff: After the parse check and the docs check, `ship.ts` runs the commit's
  changed files' non-page tests in the fix folder, starts one fix session when any fail, and parks the item if they
  still fail after the fix session. Live at the runners' restart. Sonar: passed (0 issues)
- **The queue is a folder of item files, part 3a: queue-add, queue-migrate, and queue writers switch to
  dev/queue/<lane>/.** *(M · behaviour)* 1d8f57f: `queue-migrate` now moves `app`, `bugs`, and `tests` queues and their
  inboxes into `dev/queue/<lane>/`, and `queue-add`, `groom`, `bugitems`, and `docsweep` write and read `dev/queue/<lane>/`
  once migrated. Live at the runners' restart. Sonar: passed (0 issues)
- **The queue is a folder of item files, part 3b: the feature, bug, and tests runners pick, ship, and park in
  dev/queue/<lane>/.** *(M · behaviour)* 4808b12: `buildloop.ts`, `buildworld.mjs`, `ship.ts`, `shipeach.ts`, `shipworld.mjs`,
  `park.ts`, and `shipdocs.ts` now pick the next item from `dev/queue/<lane>/` without `WORK.md: queued` commits on `main`,
  move shipped items to `dev/queue/done/<lane>/`, and park failing items in `dev/queue/parked/<lane>/`. Live at the
  runners' restart. Sonar: passed (0 issues)
- **The queue is a folder of item files, part 3c: dev board readers (landed, requeued, errors, lanedone, building, asks)
  switch to dev/queue/<lane>/.** *(M · behaviour)* 33f2379: `landed.ts`, `shipping.ts`, `queuefolder.ts`, `requeued.ts`,
  and `queue.ts` now read `dev/queue/<lane>/`, `dev/queue/parked/<lane>/`, and `migrated-<lane>.txt`. Board 1.74.1; live
  at `/reload-plugins`. Sonar: passed (0 issues)
- **The queue is a folder of item files, part 4: legacy inbox and list code removed, WORK.md lists cleaned, docs and
  DECISIONS updated.** *(M · behaviour)* 18d099e: `dev/queue/<lane>/` on the `queue` branch is the single source of truth for
  all four queues (`app`, `bugs`, `tests`, `tools`); `WORK.md` and `dev/tests-work.md` lists removed, and docs,
  `DECISIONS.md`, `CLAUDE.md`, and prompts updated. Live at the runners' restart. Sonar: passed (0 issues)
- **SonarQube javascript:S4036 at dev/runner/ts/tools/queue-migrate.mjs:45 on v1.259.13.** *(S · bug)* 18d099e: `workText` uses
  the absolute path `/usr/bin/git` instead of resolving relative `git` from PATH. Sonar: passed (0 issues)
- **An item leaves the queue when it ships, also after a doctor's push or a watchdog restart.** *(M · bug)* 33c6a02: A
  ship now records its item (state/shipping-<lane>.json: title, commit, subject) and marks it on main before the release
  starts. `run-queue.sh push <sha>` and a restart with FIRST take that title (a rebased commit still matches by its
  subject) instead of guessing from the commit subject; the match is the whole title, never a start, and no match or
  several are said in queue.log. A mark that fails writes "could not mark <title> done: <why>", and the next ship tries
  it once more. Live at the runners' restart. Sonar: the six issues listed are old code in queuedir.mjs and commands.mjs
  that the check counts as new because their lines moved; not added by this change. Sonar: skipped, 6 listed are old
  code at moved lines
- **On a calm week the Usage card is a folded card, "USAGE · 42.4 % · 2.4 % to spare · calendar 44.8 %": one click opens
  the chart and "Builds may use"; the week under the calendar reads "to spare", not "behind".** *(M · behaviour)*
  3078317: On a calm week the board now draws Usage as a folded card, like the others: its title line says the week, the
  pace, the calendar and the gate's choice, as far as they fit. One click opens the full card (the 5-hour window, the
  week chart, "Builds may use" with its boxes), another folds it; the choice is kept in its own fold ("usage-calm").
  When the week is not calm the card opens by itself. The one-line week and gate line are gone; the credit row sits
  under the folded card. Under the calendar the week now says "to spare" on the board, in /progress and in the usage
  tool; old state files that say "behind" still read. Live at the next board reload; the usage tool's new word is live
  at the runners' restart. Sonar false positives (not in lines this change touched): typescript:S6544 gate.ts:235,
  typescript:S8786 reader/usage.ts:91 and :100, typescript:S7739 tests/fixtures.ts:243. Sonar: clean
- **Park and Unpark on a Bugs or Tests row work.** *(S · bug)* 6b36c0a: The board's Park now tells run-queue.sh park the
  row's queue folder (app, bugs, tests), so a bug or a tests row is found and parked instead of "no queue item matches".
  Unpark of a bugs item now goes back to dev/queue/bugs/, as a tests item already went to tests. The board reloads by
  itself; the runners pick up the change at their restart. Sonar false positive: javascript:S2189
  dev/runner/ts/commands.mjs:54, an old loop this change does not touch (the runner's own endless loop). Sonar: clean
- **One stuck queue push cannot freeze all four runners; a cut item is parked, not deleted.** *(S · bug)* 9932b95: A
  queue git call that hangs is killed after 60 s (QUEUE_GIT_TIMEOUT_MS), with one queue.log line "queue git timed out:
  <args>", so the lock is let go. The before-push tests step now skips a change that maps to more than 12 test modules
  (a bin/core change: 231) and says so in queue.log; the tests job runs the full suite on every release. A cut reason
  "not fixed" or "never shipped" now shows in Parked: "fixed" counts only as the first word. Live at the runners'
  restart. Sonar false positive: javascript:S4036 dev/runner/ts/queuedir.mjs:74,89,91, git is looked up in PATH as
  before, this change added no new call. Sonar: 5 new are old lines (S4036 x3 git by name, S8786 x2 regexes at :195/:213
  not touched here). Sonar: skipped, 5 old findings left for the release's scan
- **A runner session that loses its login partway waits and tries the item again, and the item is not parked.** *(S ·
  bug)* de378fe: A session that ends with "disabled Claude subscription access", "Please run /login" or "Invalid API
  key" now reads as offline, like "not logged in": the runners wait and build the same item again, with no park. Live at
  the runners' restart. Sonar: one issue (typescript:S8786 session.ts:140, resultOf regex) was there before this change,
  not mine; left for the release's scan. Sonar: clean
- **A runner you stopped shows amber "stopped by you", never red STUCK, and each runner has its own Start.** *(S · bug)*
  16d09cf: A runner you stopped with stop, stop-bugs, stop-testfix or stop-tools now shows amber "stopped by you at
  20:54" on its NOW row, in its card and in the status line; no Stuck row, no toast, no red. It is read from the
  runner's log line, which stays after the runner ends. run-queue.sh has start-queue, start-bugs and start-testfix
  beside start-tools: each starts that runner alone, and a stopped runner's row has a Start for it. Live at the runners'
  restart; the board (1.76.0) reloads by itself. Sonar false positive: javascript:S2189 runner/ts/commands.mjs:54, the
  health loop is meant to run for ever (not my line). Sonar: 1 fixed
- **A feature ships only fully covered by its own tests.** *(M · behaviour)* 70da8e1: A feature build (the feature
  runner) now ships only when its own tests cover it. Its build prompt asks for one test per "What you'll see" and
  "Expected" line, written first, whatever .test-later says. At the ship, a commit that changes code in bin/ or
  dashboard/ must change or add a test file, run each changed Python line in those tests (Python's trace, a recorder in
  each test process), and have each changed dashboard/ui component named by a changed test; if not, the same fix session
  as a failing test starts (Opus once, then park), told the lines. Bug and tools builds are unchecked. Live at the
  runners' restart. WORK.md's Rules for building (root file, outside dev/) still says tests may wait; it waits for a
  hand edit. Sonar false positive: S8786 dev/runner/ts/buildloop.ts:95 and :110, S6544 :132 and :249, old code that only
  moved down by my added lines. Sonar: skipped, the 4 shown are old lines moved down
- **The feature runner starts and ships nothing while the Bugs queue has an item.** *(M · behaviour)* 545be11: The
  feature runner counts the item files in bugs/ on origin/queue (fetched fresh) at each pass, before docs, plan and
  build. With one or more it starts no item, says "waits: N bugs queued" once, looks again in 5 min and says "goes on:
  no bugs queued" once when none are left. A ship that meets a bug just before its push pushes and releases nothing
  ("<sha> not pushed: N bugs queued"): the answer is "held", the item is neither shipped nor parked and is built again
  once Bugs are empty; an item built on top of it is kept too. The bug, tests and tools runners never look, and bug
  fixes still release. The runner writes the count to state/.queue-bugs-wait and the Features heading on the dev board
  says "waits: N bugs queued" from it (board 1.76.1, live at once). The runner side is live at the runners' restart.
  After it ships, run `dev/run-queue.sh resume queue` to end the hand pause. Sonar: skipped, the 6 it lists are old
  lines of buildloop.ts, buildworld.mjs and commands.mjs whose numbers moved; none comes from this change
- **A plan, groom, triage or docs sweep that answers READY with a word or a path is not failed: only a READY with a
  commit id is checked.** *(S · bug)* 42a8f87: The runner now checks a READY answer's second word only when it looks
  like a commit id (7 to 40 hex characters). "READY groom", "READY triage" and "READY <plan path>" come back as they
  are, so plans, grooms, triages and docs sweeps finish as before 10-25; a build's made-up sha is still refused. Live at
  the runners' restart. Sonar: the one new issue (typescript:S8786 session.ts:140) is in resultOf's old regex, not in
  this change; left for the release's scan. Sonar: clean
- **Runner prompts point at the queue folders, not the old WORK.md lists.** *(M · bug)* 69038c4: The build, plan, groom,
  errors triage and docs sweep prompts now name dev/queue/<lane>/ (and parked/, done/) instead of WORK.md's lists and
  dev/tests-work.md. A build that ends WAITING with a question is parked by the runner with that question and the lane
  goes on, so the same item is no longer built twice; it does not count toward the two parks in a row. App and bug
  builds are told to write an item built in parts to a file the runner names, so the item stays queued until its last
  part (an old file is cleared before each build). A groom fold is queue-add for the merged item and groom drop for each
  part. Live at the runners' restart. Sonar: the 9 issues listed are in lines this change did not add (the
  prompt.replace regexes, the await in conditions, names.ts slugOf, buildworld/toolsworld `then` and PATH), left as they
  were. Sonar: skipped, only old lines named
- **The tests job's SonarQube scan stops half way, and queue.log hides why: it keeps a stack line, not the error.** *(M
  · bug)* 39b3d2c: A failed scan now keeps the scanner's first ERROR line in queue.log (and on the Tests card's log
  line), never a stack or WARN line; the script prints that line first, then the last 5 lines. The scan's copy gets the
  devboard's plugin types, so the tsconfig parse warning is gone, and the JavaScript/TypeScript part is set to 4 GB.
  Still open: the scan by hand still dies in that part on this Mac (the scanner image is amd64 only, emulated); that fix
  stays queued as a new item. Live at the runners' restart. Sonar: clean
- **A build runner restarts itself when its own code changed, like the watchdog and the tests job do.** *(S · bug)*
  b1083b2: The bugs, tests and tools runners take their code stamp at the start. When it changes, an idle runner (after
  each nap of the empty list) and the tools runner between two items say "its code changed: it starts again on the new
  files" and ask for their own restart (mark, STOP file, restart-wait), as run-queue.sh restart does for one runner. A
  runner in the middle of an item finishes it first; one that was stopped stays stopped. Live at the runners' restart.
  Sonar false positive: typescript:S8786 buildloop.ts:104,119 and toolsloop.ts:58,71, old regexes my change did not
  touch (their lines moved). Sonar: skipped, 4 old regex findings not from this change
- **The watchdog times a ship's changed-file tests as its Push.** *(S · bug)* cf7607c: The ship now says one line before
  its changed files' tests start. The watchdog and the board read it as a Tests stage, timed against earlier test runs,
  and a run whose report file keeps growing counts as alive. Push starts when the tests end. Live at the runners'
  restart; the board reloads by itself. Sonar: clean
- **A waiting runner wakes within 30 seconds of a gate change or its STOP, and says it.** *(S · bug)* de037f6: A runner
  that waits (usage gate, lock on origin, empty list) now says why the wait ended: "gate changed: going on" or "STOP
  file: the wait ends". The tests runner's recheck looks at STOP between two items, ends after the test running now, and
  says "rechecking N queued tests" first when N is over 3. Live at the runners' restart. Sonar: 2 left, not mine:
  typescript:S8786 buildloop.ts:104 and :119, old regexes this change did not touch. Sonar: skipped, 2 old issues only
- **A ship stops when its item was parked, dropped or changed since the build began.** *(S · bug)* 7819948: A ship now
  reads its item's file in the queue again just before the push. If the item is parked, gone, or its text differs from
  what the ship began with, nothing is pushed and queue.log says "not pushed: its item changed since the build began".
  The branch stays and the item is built again; it is neither shipped nor parked. An unchanged item ships as before.
  Live at the runners' restart. Sonar: skipped, timed out
- **The tests job's SonarQube scan still dies in its JavaScript/TypeScript part on this Mac.** *(M · bug)* 5806db1: The
  scan now runs on the Mac (the npm scanner, @sonar/scan 5.0.2, with the runner's node) instead of in the amd64 Docker
  image, whose emulated Node died in the JavaScript/TypeScript part. A full scan of main took about 2 minutes here and
  ended with exit 0; the server still runs in Docker. A failed scan prints the last 20 lines when it has no ERROR line,
  and the error reader knows the npm scanner's "[ERROR]" lines. The ticket board's types are copied into the scan's copy
  too. Live at the next scan. Sonar: clean
- **A release is cut only when the app changed: bug fixes bump the patch, features the minor, test and dev work wait.**
  *(M · behaviour)* a1ff16e: A release is cut only when a file the app ships changed since the newest tag
  (releasefiles.py `shipped`: not tests/, dev/, plugins/, .github/ or the development docs); else queue.log says
  "nothing to release: no file the app ships changed", and the watchdog starts no cut for it. The bump comes from the
  lane: a bugs push gives the patch, a queue push the minor, both in one cut the minor (kept in state/.release-kind
  until a cut lands); an **Added** line decides only a cut made by hand. ship-docs refuses a CHANGELOG section from a
  tests or tools build, and their prompts say so. Live at the runners' restart. Sonar false positive: typescript:S7739
  dev/runner/ts/push.ts:81,93,110, `then` is the Doing field of the ship lock's note (hold.ts), not a promise; the lines
  only moved. Sonar: 1 fixed
- **SonarQube javascript:S4036 at dev/runner/ts/queuedir.mjs:74 on v1.259.21.** *(S · bug)* 16c5422: The queue folder
  code now runs git by its fixed path (/usr/bin/git) and not by a search through PATH. The test that fakes a hanging git
  sets QUEUE_GIT for it. Two regexes on trailing spaces became trimEnd. Live at the runners' restart. Sonar: 1 fixed
- **"Needs your answer" lists only what waits for the maintainer: a cut item and an item already sorted never show
  there.** *(S · bug)* b131ea3: /progress no longer lists a cut tools item (its why starts "cut:") or a WORK.md Waiting
  entry whose text file in dev/parked/ is gone. A plain parked file and an entry whose file exists still show. Board
  1.76.3, live at the board's reload. The 22 old WORK.md entries are still there: they need `run-queue.sh groom drop
  waiting` for each, in one batched push, which a build may not run. Sonar: clean
- **SonarQube Web:S5254 at dev/specs/cardtop-proposal.html:4 on v1.261.3.** *(S · bug)* 63c2da7: The cardtop proposal
  page now says its language (lang="en" on the html tag), so screen readers read it right. Nothing else changed. Sonar
  false positive: Web:PageWithoutTitleCheck dev/specs/cardtop-proposal.html:1, the page has a <title>cardtop</title> in
  its head. Sonar: 1 fixed
- **SonarQube typescript:S8786 at dev/runner/ts/buildloop.ts:104 on v1.261.3.** *(S · bug)* a4b263b: The build prompt's
  trailing blank lines are now cut with trimEnd instead of a backtracking pattern, in both places in buildloop.ts. The
  prompt text stays the same. Live at the runners' restart. Sonar: clean
- **A runner's red error is a row of the Errors card, sorted by the errors loop; Notifications keep only news.** *(M ·
  behaviour)* 3d2426f: A runner stop, a bug runner stop, an inbox file not applied and a Stuck row are now Errors rows
  (source Runner, Bug runner, Tests runner or Stuck), taken once each by errorwatch from the board's read, triaged by
  the errors loop into the tools queue ("queued: tools bug <title>") and told once to the dev chat ("Error: <source>:
  <what>. Queued: ..."). Notifications keep releases, test results and costly builds. The board reloads by itself (Dev
  board 1.77.0); the loop's new steps are live at the runners' restart. Known gaps: a dev chat line is not sent again if
  no dev session was there; the board's read runs inside errorwatch's lock. Sonar: clean
- **Sonar skips dev/specs/ and dev/mockups/, and each scan's new findings become one item, grouped by file.** *(S ·
  behaviour)* ccb8215: The scan already left out dev/specs/ and dev/mockups/; now sonar.ts also never queues an issue
  found there. A scan's new reliability and security issues become one item per lane ("SonarQube: N new findings on
  vX"), grouped by file, a line each with rule, line and message, instead of one item per issue. Keys are still kept
  once in sonar-seen.json; no new finding, no item. Live at the runners' restart. Sonar: skipped, SonarQube not running
- **A day on the week chart lights up on hover, and a click opens the Day view on that day, with its hours split by who;
  ‹ › walk the days.** *(M · feature)* d372834: On the Usage card's week chart (Ghostty), the pointer on a day lights
  its column and shows a box with that day's numbers (use against the share the week allows, builds, your sessions, PR
  Watch); a click opens the Day view on it. The Day view now counts any day's own use from 0 at its first hour (today
  too), as three bands (builds, PR Watch, your sessions), with an hour strip, a legend and the day's table; ‹ › walk the
  days and "back to the week" returns. Day from the dropdown still opens today; the open day is kept across reloads.
  Live at the board's reload (version 1.78.0). Sonar: clean
- **WORK.md keeps only "Resume here" and "Rules for building"; items live only in the queue folders, and the runners
  stop writing work.md lines.** *(M · behaviour)* 5474b6e: Part 1 of 4: the tools runner writes nothing to work.md any
  more. A landed item is only pushed to main (no "work.md: <title> done" commit), its file moves to done/tools/ on the
  queue branch, which the board's Tools Done already reads. A parked item moves to parked/tools/; one with no file is
  only said in queue.log. The start no longer runs queue-migrate or tools-work (tools-work is gone); tools-flight takes
  an item's title, size and kind from the queue folder's files, the whole title first. Live at the runners' restart.
  Left for part 3: a part built has no sha, so Tools Done no longer lists it; the board's "End the build session"
  question and two reader comments still name work.md's Waiting. Sonar false positive: typescript:S8786
  toolsflight.ts:36, toolsland.ts:95, toolsloop.ts:54 and :67, javascript:S7739 toolsworld.mjs:47 and :189, S4036
  toolsworld.mjs:52, old lines of the file, only their line numbers moved. Sonar: clean
