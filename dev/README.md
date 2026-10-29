# pr-watch-tools

Tools for building pr-watch, in the repo's `dev/` folder, used from a Claude session opened in the pr-watch clone. Not
part of the product: the app never ships them. The maintainer, 2026-10-13: "I want to be able to continue development
from any github host or machine, so pr-watch-tools has to become part of the repo". Every folder they use comes from
where the clone is (`runner/ts/world.mjs`'s `folders`): the tools root is the clone's `dev/`, and each work
folder is `work(<name>)`, together in `../pr-watch-work/` beside the clone (dev, bugs, testfix, fix, bugfix, testfix-fix,
park, park-bugs, park-testfix, queue, queue-bugs, queue-testfix, release, ship, test, tools, plus rust and rust-fix; the maintainer: "yes group them"), unless `PR_WATCH_WORK` names
another place. `setup.sh` keeps them really in `pr-watch-work.noindex` (Spotlight skips that name; the maintainer,
2026-10-19: "yes") with `pr-watch-work` a link to it; both paths name the same folders.

## Continue on another Mac

1. `git clone <origin> pr-watch && cd pr-watch`
2. `./install.sh`: PR Watch itself, from this clone.
3. `dev/setup.sh`: the work folders, the runner's state from `dev/defaults/`, its LaunchAgent, the dev board, the dev
   session's hooks and Claude's memory notes (`dev/memory/`), then gh's and Claude Code's logins; it names the one
   command for each thing still missing. Run it again at any time: it changes only what is missing.
4. Open Claude Code in the clone (`claude`): the dev board loads there. A new Mac's runner waits, stopped, until you
   press Start on the dev board (`run-queue.sh start`).

Two Macs that both run the runners (the maintainer, 2026-10-13: "Lock on origin"): only one builds at a time. Before
each build a runner takes `refs/runner/lock` on origin, a commit whose message is "<host> <time>", pushed with a lease
on the value it read, so of two pushes only one wins (`runner/ts/originlock.ts`). The health loop renews it every
5 min while a runner runs and lets it go once none does; Stop lets it go too. A lock not renewed for 30 min is free.
Held by another Mac: no build starts, and queue.log, `run-queue.sh status` and the dev board's top line say "another
Mac runs the builds: <host> since <time>"; it tries again every 5 min. No network: it keeps the lock it holds and
starts nothing new until it can renew. What it found: `state/origin-lock.json`.

Layout:
- `run-queue.sh` at the top: the one entry the hooks and skills call (the queue runner, below); `run-queue.sh boot`
  is what the LaunchAgent `local.pr-watch-runner` runs at login: `start`, unless you stopped the runners.
- `setup.sh`: a Mac ready to develop from this clone (above, "Continue on another Mac"); `defaults/`: the runner's
  state a new Mac starts from (`gate.json`, `sessions.json`).
- `memory/`: Claude's memory notes for this project; Claude Code's own folder for them is a link here (`setup.sh`).
- `runner/`: the runner itself, in TypeScript, in `ts/` (below), and the helpers it calls (queue-*, park,
  rebase-resolve, changelog-merge and ratchet-merge, live, health-check, errorwatch with errorstore and cameback; `follow`, a runner
  session followed live in a Ghostty window: the board's Session and a click on a session's name in Sessions;
  `endsession`, Sessions' End and Clean up, which end a pid only while it is still that session: its process runs,
  its record names it, it started no later than the record), `run-queue.sh ship-docs` (`ts/shipdocs.ts`; build
  sessions run it by its path, so run-queue.sh is executable in git, as is every script with a #! line: `ts/tests/bypath.test.mjs`; it refuses release notes
  with an untagged line or, by the build's own writing-std `check.py`, a sentence over 25 words: `ts/writingcheck.ts`;
  and a build that adds `cursor: pointer` under `dashboard/` (`vendor/`
  aside), naming its lines, since a plain control has the arrow, as in a Mac app: `ts/handcheck.ts`; and a build whose
  `tests/looks/` picture shows a real word (a team's ticket key, a listed word, a login or name in PR Watch's
  `authors.json`), naming the word and its half: `ts/namecheck.ts`; both read what the build adds, not committed
  yet, through `ts/builddiff.mjs`; it takes only `--changelog` (the maintainer, 2026-10-27: the queue is a folder, WORK.md
  keeps no items): a build on the old prompt may still pass `--remove` and `--in-progress`, ignored),
  `prompt.md` (the build sessions' prompt; a changed skill gets update-skill's check script by its path, and
  update-skill itself is the maintainer's); the tools runner: `tools-runner.sh` (a few lines: its loop runs in
  node, `ts/toolsloop.ts`), `prompt-tools.md` (its
  build sessions' prompt), `prompt-plan.md` (the plan sessions' prompt, every lane);
  `run-queue.sh tools-flight <stage>` (`ts/toolsflight.ts`: whoever builds a tools item says each stage: build, check, merge, live, done; `--by hand`);
  `run-queue.sh groom` (`ts/tools/groom.mjs`, `ts/groomsort.ts`; the one order of every list:
  `devboard/hooks/reader/order.ts`; the grooming: below); `run-queue.sh docsweep` (`ts/tools/docsweep.mjs`, `ts/docsitem.ts`: the daily docs
  sweep's record and the item it queues: below); `ts/records.mjs` (what the groom and the docs sweep share: a record
  saved in one step, an entry added under a lock, a new file under a free name); `run-queue.sh settings [bugs]` (`ts/settingsline.ts`: a runner's session settings,
  below); `ts.sh` (node for the runner: `find_node`, `run_node`) and `ts/`: the runner in TypeScript, by node
  (below).
- `run-queue.sh progress` (`runner/ts/tools/progress.mjs`), for the progress skill (it lives in pr-watch's
  `.claude/skills/progress`, a link to `skills/progress`, and calls it; `dev/setup.sh` links each folder of `skills/` there as it links the board): it hands its arguments to `devboard/progress.mjs`, the board's own read run
  by node. The readers that were in `board/` (progress.py and its parts, testsjob, boardstate, suitelog, defaultmodel) moved into the board on
  2026-10-07: `devboard/hooks/reader/` (below).
- `run-queue.sh health [--json]` (`runner/ts/devhealth.ts`, the facts in `healthworld.mjs`, `runner/ts/tools/health.mjs`): the dev
  side answers "am I healthy?" itself (the maintainer, 2026-10-28: "the dev board checks its own numbers"). Green is
  `dev: green` and exit 0; else one line per problem, `<what>[ since HH:MM] · <owner>`, and exit 1; `--json` gives
  `{"green", "problems": [{rule, what, since, owner, line}]}`, the same lines. No AI, reads only (the board with `--peek`).
  Five rules, each a function and a test (`runner/ts/tests/devhealth.test.mjs`): (1) the watchdog looked in 10 min; (2) every
  lane that should run runs (a stop, a pause or an off of yours is no problem); (3) nothing "left for the maintainer" and no
  item parked by the runner since you last saw the board; (4) the board's counts, running and building agree with
  `dev/queue/<lane>/`, the tmux sessions and the log's last start; (5) the runners' health check not red over 30 min. The
  health loop (tmux `pr-watch-health`, `state/health.json`) is `run-queue.sh health-loop`.
- `usage/`: `usage.ts` (`run-queue.sh usage`: the usage hook, the get-usage skill, the dev board; its parts `logs.ts`, `reading.ts`, `watch.ts` and `words.ts`, its reads and writes in `usageworld.mjs`, Python's rounding and times in `py.ts`), `builds.ts` and `budget.ts` (the builds' own use and budget; `--series` gives the week, the builds' and PR Watch's use as courses, your sessions are the rest), `curve.ts` (the builds' and the pause curves), `pieces.ts` (auto (daily)'s line in pieces), `workday.ts`, `tenths.ts`, `buildcost.mjs` (`run-queue.sh buildcost`), `limit-alert.mjs` (`run-queue.sh limit-alert`) and its data, `usage-*.json` (not in git).
- `hooks/`: the dev session's hooks: `sessionsize.ts` (`run-queue.sh session-size-reminder`, on each prompt) and
  `resumeclear.ts` (`run-queue.sh resume-after-clear`, after /clear), each with its `.mjs`.
- `queue.log` says who pressed: every Pause, Resume, Start, Stop and setting change ends "by you, on the board" (the board's calls set `PRW_BY=board`) or "by Claude, from the command line"; a setting line gives its old and new value. The Gate box's mode is not logged yet.
- `queue.log`'s cost on each session line is that session's own: its transcript and its agents' (`run-queue.sh usage --session`,
  by its session id), the same as `run-queue.sh buildcost` and the dev board show; `usage --since` stays for all use.
- `state/`: what the runners, the watchdog and the readers write as they run (not in git): `queue.log`, `live.log`,
  `gate.json`, `gate-pieces.json`, `usage-refill.json`, `health.json`, `tests-job.json`, `flaky.log`, `tools-flight.json`, `groom.json`, `.groom-wanted`, `.groom-wanted-tools`, `.parked-sorted` (the parked sort is done), `.groom.lock`, `.groom-tools.lock`, `docsweep.json`, `sessions.json`, `plans/` (the plan sessions' files, each removed when its item ships or is parked), `.lane-ids` (the state files carry the lane ids: `start` moved them once, while everything was down, `runner/ts/laneids.mjs`; before it, the old names), `lane-<id>.json` (each lane's names: `devboard/hooks/reader/lanetable.ts`; its marks: the watchdog's seen and tries, the last sha shipped, Done's Mark all seen; `runner/ts/lanestate.mjs`, the old small files moved into them once by `cli.mjs`), the switches (`MAINTENANCE` (maintenance mode: a parked item's `Waits: maintenance mode` reads it), `PAUSED`, `PAUSED-<id>`, `STOPPED`, `STOP`, `STOP-bugs`, `STOP-tools`,
  `gate-override`) and the marks and caches (`.release-kind`, `.tested-tag`, `.changed-since`, `.night-ran`, `.watchdog-up`, `.watchdog-stuck`, `.watchdog-cut`, `.watchdog-claude-quiet`, `.progress-*`, `.tsc-updated`, `flow.json` (the flow watch's open signals),
  `.restart-<tmux session>`, `.tools-idle`, `.gate-claims.json`, `.gate-ask`, …), `archive/` (the logs' past days, one file per log per day:
  `queue-2026-10-28.log`, `.gz` a day after), `.logs-day` (the day of the last log step) and `.logs.lock.d` (its lock).
- `sessions/`, `inbox/`, `parked/`: each session's answer and logs, new queue items, parked items (not in git). A file in
  `sessions/` goes the keep days (see Logs) after its last write.
- **Logs** (the maintainer, 2026-10-29: "yes, same rule for dev logs"): `state/*.log` hold only today. Once a day the health
  loop (`runner/ts/logrotate.ts`, under one lock) moves each log into `state/archive/` and gzips it a day later (the logrotate
  way: the writers append one line at a time, so the next line starts today's file); archives past the keep days go, and so
  do `sessions/` files that long after their last write and the mockups' `.chrome` profiles. The keep days: 7 by default,
  `run-queue.sh set-setting keep-logs-days <7 to 365>` (`keepLogsDays` in `state/sessions.json`). The table of every log,
  who writes it and how long it lives is `devboard/hooks/reader/logtable.ts`; `runner/ts/tests/logtable.test.mjs` fails on
  a `state/` log a source writes that the table lacks. Readers that need past days (shipped this week, the stuck-lane
  clocks, the health rules, the flaky days) read the archive and today through `pastLogLines` (`reader/io.ts`) or `pastLines`
  (`runner/ts/logrotateworld.mjs`); the rest read today only.
- `queue/`: the queue's items, a pair per item, `queue/<lane>/<id>.json` and `queue/items/<id>.md`, written only by code (finished ones in `queue/done/<lane>/`;
  parked ones, every lane's, in `queue/parked/<lane>/` with `parked {at, why}` (back with Unpark, its queued time new) and
  `Waits:` lines (`state machine step N`, `maintenance mode`, `the maintainer's word`; `hooks/reader/parkwait.ts`): the
  watchdog checks them each look (`runner/ts/parkwaits.ts`), and when all are met the item goes back in its lane
  (`unparkAll`), with one line "Moved to queue: N items (<condition>)" in queue.log and to pr-watch-dev; a step is met when
  done/ has an item `sm-step<N>` or `sm-step<N>-...` and none is queued or parked; a wait it cannot read keeps the item
  parked and its Parked row says "can't check '<text>'"; a failed move is one Errors row, tried again at the next look; the parked items of 2026-10-27 are sorted once by the watchdog's look (`runner/ts/parksort.ts`: a Waits line, to later, deleted or back), done once `state/.parked-sorted` is there;
  valuable ones for later in `queue/later/<lane>/` with a `valuable` line (`queuedir later`, back with `queue-it`); a cut
  one goes to later/ when it has a `valuable` line, else it is deleted, and a merged or replaced one leaves outright. An item
  that needs other items stays in its lane with `needs` (ids); every runner skips it until each is in `done/` of any lane
  (`hooks/reader/needwait.ts`); its queue row adds a dim line "waits for <title>", or "<name>: not in the queue" for one in later/ or nowhere. Every
  move is one `queue.log` line: what, from, to, why, by whom; a delete names the commit on `queue` to restore from):
  the worktree of the branch `queue`, ignored by main (`runner/ts/queuedir.mjs`, `run-queue.sh queuedir`); the tools lane has its folder, the others follow; the Rust lane has its folder `queue/rust/` too (its share of the week comes in part 3).
  The coming layout (an item's JSON in its state's folder, its content in `queue/items/<id>.md`) is held by
  `devboard/hooks/reader/item.ts` (pure; the board imports it too) and `runner/ts/item.mjs` (reads and writes). The queue's
  readers, the runner's and the board's, take an item as `<id>.json` + `items/<id>.md` as well as `.item`; so do the moves
  (done, park, unpark, drop, remove, replace, forget: the JSON changes folder and field, the .md stays). A new item is written as a pair.
- `pictures/`: screenshots and mockups (shoot, mock, page-shots, panel-states, side-by-side: `run-queue.sh
  side-by-side`, `side-by-side.mjs` and `sidebyside.ts`), `chrome.py`, the headless Chrome of mock (side-by-side's:
  `chrome.mjs`), `neutral.ts` (its files: `neutral.mjs`) and `neutral-words.txt`, the neutral names side-by-side
  draws its mockup with (PR Watch's tracked files keep no real names: ticket keys, repos, teammates, the company,
  the logins and names in PR Watch's `authors.json`; a picture inside the mockup is blurred; a real word counts
  whole or as one part of a CamelCase name, as in "nxtLedger"), `realwords.ts`, the real words a finished
  picture still shows, read by `readwords.swift` (the Mac's own text reading, headless, in
  tiles of 1000 device px) and blurred by `blurboxes.swift`, each built once into `~/.cache/pr-watch-pictures/` by
  `swifttool.mjs`, `pagecss.py`, the page's styles for mock, and `contrast.js`, shoot's
  `--scan`: it reads rgb(), rgba() and color(srgb …), as Chrome gives a color-mix(); a text whose colour or background
  it cannot read is skipped. Their output goes to `shots/` and `mockups/` at the top (not in git).
- `devboard/`: a Claude Code mod, `/devboard`: cards as in `specs/restyle-devboard-reference.png`: under its top line
  (its name and live time; no Close button, the pane's own ✕ or Escape closes it) the RUNNERS card
  (`hooks/components/Runners.tsx`), across the board: Pause or Resume for every runner, and Stop, at the right end of
  its title line (stopped by you, Start); in it the NOW card, each runner's state a line, in columns: the names
  padded, the states at one x (at most 30 wide, a longer one cut with … and whole on hover), its own use of the week
  right-aligned, then two columns after it Pause (Resume while you paused it) and Session (while it runs one) as on its
  In flight card since v1.177.3, the others' use, then the
  watchdog's line (`hooks/runnerrows.ts`, `hooks/components/Now.tsx`); under it the SETTINGS card, the runners'
  session settings, each runner in its own thin box (`SettingsBox.tsx`), with a plan line and a
  build line: model and effort, the build line's workflows too, each
  a button that moves it on: the model from /model's five rows (Default, Opus, Fable, Sonnet, Haiku, each with its version and line), "default" saying which
  model it is, "default (Opus 5.5)": the one the lane's latest session on the default ran on, else Claude Code's own
  setting, else "not known yet" (`hooks/reader/defaultmodel.ts`); the effort default, by size (S medium, else high) to
  max; workflows on and off; each runner's source, a radio: subscription, API credit or cloud (`specs/cloud-builds.md`, "The API credit"); written to
  `state/sessions.json`); then the runner's
  banner (the board is one column, every line fitting its width: the top group first, with no heading, then five lane
  headings, Features, Bugs, Tests and Tools, each over its In flight card and its Queue, the Tools one folded at first:
  `hooks/lanegroups.ts`, `hooks/components/LaneGroup.tsx`; a heading says its runner's state and count, "▾ FEATURES  ● building
  · 3 waiting", and folds its lane when clicked; the top group is Usage, Waiting, Sessions, the log when opened and Released), Stuck (what waits on nobody: a stop, a failed test, a lane out of the watchdog's doctors ("tests job: 3 of 3
  doctors used, next free at 17:09": amber while that lane runs, red while it is stopped or stuck), a channel message to PR Watch's
  review side or this dev session unanswered for 5 min (messages to your own repo sessions are theirs), input typed into a PR Watch session and not sent; one green line when calm), In flight (a runner's plan session draws the Build stage running with "planning" and its minutes; the journey bar,
  the stages Build, Check, Push, Release (a build that changed only WORK.md says "nothing to release · already shipped in vX", done, no release time), its build's own cost against the usual one, in % of the week as the Usage
  card counts it ("this build ≈ 2.1 %, usual ≈ 0.8 %"; M units while the week is not calibrated;
  `hooks/reader/owncost.ts`, `hooks/weekshare.ts`); its edge pulses green while the
  runner works, a Claude session of its own or a stage running, steady green with reduced motion; grey while it
  restarts, red only when it stopped; with nothing in flight, what its runner waits for: the ship lock ("Waits for the
  bug runner's release v1.154.3." "Since 13:25. Then it pushes the queue change."), stopped and why, paused by you or
  by the health check, the usage gate ("Waits for room · about 02:10.", `hooks/runnerwait.ts`), "Nothing builds or ships now." only when it has
  nothing to do; the bug runner's and the tools' In flight the same, one card for every lane
  (`hooks/lanes.ts`: each lane's title, stages, state, edge, Pause and Watch; `hooks/components/Lane.tsx` draws any
  of them, its stages as cards where wide, as lines where narrow); an item built in parts names
  the part and what it does, "One look across the app, part 2 of 5: the main page's rows, …", from the item's own "Next, part N:"
  line or the item's own text, a part handed to its check from its commit's title: `hooks/reader/parts.ts`), Queue under it (Queue, Bugs and Tests read the item files of `dev/queue/<lane>/`, never WORK.md: `hooks/reader/queuefolder.ts`), Bugs under it (the bug
  runner's item, its stages as In flight's, its state; red stopped, amber not running), the Tests heading, where the Tests job card was (each
  release's changed files' tests, the full suite once a night; the heading says the last run after the lane's count: "last run v1.72.3 ·
  2 failing · 1 queued", "last run v1.72.2 · passed", "testing v1.72.3 · 10 of ~38 min" while it runs, amber "not running"
  or "job paused"; Start (while it does not run), Pause (Resume while you paused it) and Log on its line; Log on a failed run opens a pane of its own,
  "Suite log · vX.Y.Z", that takes the keyboard and closes on Escape: what failed first, each failed test or check
  with its first error lines, then the whole log, scrollable; `hooks/reader/suitelog.ts` reads it), Usage (two lines of one shape,
  the 5-hour window, then the week, each its % and a thin bar (the week's, the calendar's and the gap with one decimal, "18.9 % · 2.3 % ahead", "calendar 16.6 %", so they add up; 2026-10-20), the week's with the calendar ┃ and the pause ┇ marks; in Ghostty a day of the week chart lights on hover and a click opens the Day view on it, split by who (builds, PR Watch, your sessions), ‹ › walk the days (specs/board-ghostty.md);
  under it grey lines, each led by its mark: the calendar and when the week resets, then the gate's rows, their
  controls in one row, "┇ Builds may use [the whole week ▾]" (a dropdown of seven choices, each with what it does now,
  after Rules below), under it the choice's box (its number, ▲ ▼, the arrow keys, or a click on the number to type
  it; the calendar's second box is the gap) with a word or two after it, then a line of what it does now, wrapped; in
  the calendar's choice where builds pause and, while they wait, "builds go on about Thu 14:20,
  in about 18 h" (the time from the zig-zag where the week's hours were read, else usage's, with no how long); a
  press shows at once and is written to state/gate.json after a run of presses, the latest last, the chart following
  then; "no pause from Sun 20:00" last; any other line that does not fit drops its last part), Queue · Bugs (each under its own In flight card, Queue
  under In flight, Bugs under Bugs in flight; each list as its runner works it, its counts in its title, "1 building · 29 waiting";
  its first row the item being built: a spinner, its title in blue with a light along it, "building"; the rest
  numbered from 1; an item built in parts ends "5 parts · 1 shipped", grey, shipped counted from the released
  commits that name a part; every list (each lane's Queue, Done and Parked, Released) is drawn by one list
  card, `hooks/ui/List.tsx`, with the same title line and border; in its title line, before its ▲ ▼, a dropdown for how many items it shows, "4 ▾": 4, 6,
  8, 10 or all, 4 at first (the board's own dropdown, as every dropdown on it: a click opens its list over the card,
  nothing moves, a click on an option picks it, a click elsewhere or Escape shuts it, ↑ ↓ and Enter work, near the
  bottom it opens upward: `hooks/ui/Dropdown.tsx`, `hooks/dropdown.ts`, `hooks/dropdownio.ts`); ▲ ▼ only when items are hidden, the scroll by that many; the pick kept across reloads in
  $.state, `hooks/listsio.ts`; each queue, the tools' too, dims the items the 5-hour window will not reach under a
  line "── window resets 03:50 · ≈ 6 % left ──" and fades those the week will not reach under "── the week runs out
  here · resets Mon 08:00 ──", with the gate on also "── builds pause here from ≈ 02:15 · go on ≈ Tue 09:00 ──"
  (from: where the zig-zag meets the pause line, the Day view's time, `hooks/dayview.ts` waitOf; "builds wait now"
  past it; yellow, as the pause in Usage's chart, the items under it faded all the same; over the first
  item whose build does not fit under the pause point when it starts, with what starts before it in any runner, as
  the runners' gate: `hooks/gateroom.ts`,
  after its runner's items before it built in their usual time, `hooks/reader/buildtime.ts`; when the calendar
  lifts the pause point over it; "no pause from Sun 20:00" when that comes first, the pace line from `hooks/reader/weekstart.ts`, the time from `hooks/gate.ts`); each item expected to
  cost what the last 10 builds of its size and kind cost on their own, the runners taking their items in turn (one
  stopped, off or paused by you takes none, and none from its pause here on; Resume gives it its turns again):
  `hooks/forecast.ts`, `hooks/reader/expected.ts`, `hooks/reader/buildcosts.ts`, kept in state/.build-costs.json), Released (with each item's cost; 3 until more are picked from its dropdown), Waiting (the inbox,
  the flaky tests of the last 7 days, the doctors, what the groom asks you about and how many docs fixes the daily docs sweep queued), and the Tools lane at the very bottom, below the other lanes
  (its heading "▸ TOOLS  building since 14:02 · 3 waiting · 0 done · 1 parked", or "paused · 22 min built" while paused; folded at first; "devboard updated to <v>" first
  after the board loaded a newer version, with one toast; open, as the lanes above: their In flight over their Queue: dev/queue/tools/'s item files, the item
  being built, "built by the tools runner" or "by hand", from `state/tools-flight.json`, its size, kind and stage and
  its stages Build, Check (tests and the type check), Merge (onto main, pushed) and Live (the clone took it, the runners
  after their restart; the board reloads by itself), the last two held while they wait (an item done is in flight no more;
  while a fix session works on a failed check the status line says "Check failed 23:05 (tests) · a fix session fixes it · 1 h 12 m", counted from the failure),
  with nothing in flight why the tools runner builds nothing ("Tools runner paused by the usage gate · room about 06:59"),
  and "Last done <title> · 15:30"; then
  the queue folder's items, that item first, with the same dropdown, 4 at first; never a branch; then their Done:
  the `queue` branch's "done: <title> (<sha>)" and "part: <title> (<sha>)" commits,
  `hooks/reader/toolsdone.ts`).
  Every lane ends with its Done, under its Queue (Features, Bugs and Tests: the commits the lane's own "pushed <sha>
  to main" lines name, each live at the next release commit on main, `hooks/reader/lanedone.ts`): the items gone live
  since its Mark all seen was last pressed (never pressed: today's), newest first, "10-24 15:30  <title>  Sonar: <clean / N fixed / skipped>  <commit>" (the build commit's "Sonar:" word, `hooks/reader/sonarword.ts`; none for a commit without it),
  with the same dropdown, 4 at first; [ Mark all seen ] on its title line, folded too, the press kept in
  the lane's file (`state/lane-<lane>.json`, written by `run-queue.sh lane-mark`); an empty Done is not drawn; every heading says "N
  done", 0 too (`hooks/components/Done.tsx`). Every lane's last part is its Parked ("10-24 09:12  <title>  <why>", newest
  first, the same dropdown): the lane's parks, the files of `dev/queue/parked/<lane>/` (`hooks/reader/lanepark.ts`); the row under the pointer ends
  with [ Unpark ] (`run-queue.sh unpark`), a queue row with [ Park ] (`run-queue.sh park - "parked by you" <title> <lane>`;
  tools: `queuedir park`), each moving the row at once (`hooks/parkio.ts`); a queue row with an unmet need has one more dim line, "waits for <title>" (`hooks/components/QueueList.tsx`); the queue row under the pointer sits on a faint band, its text bold and its tag in the text colour; an empty Parked is not drawn; every
  heading says "N parked", 0 too. Waiting has no Parked row. The NOW card in the RUNNERS card: the runner's, the bug runner's, the tools runner's state a line each, then the others' and the watchdog's ("paused by you" for a runner you paused), each runner's line ending with Pause (Resume) and Session as its In flight card since v1.177.3 (`hooks/components/Now.tsx`; the others and the watchdog have none), each runner with its own use of the week so far and then the other runner sessions' ("● runner        running   ≈ 31 %" … "  others   ≈ 6 %"; each session's transcript and its agents' from the week's start, by runner: `hooks/reader/shares.ts`, kept per session in state/.progress-shares.json; on a narrow board the state is cut with …, never the name or the share). Bars are one row of ━ with the marks on it. Clicks: every card and line has a hit
  layer over it (hooks/hit.tsx, a Client that draws nothing) and the background one under it (a list card has one
  over its rows, one over its title's words and one under it all, none over its dropdown and ▲ ▼: `ListCard` in
  hooks/ui/layers.tsx; an open dropdown's list lies over everything: `hooks/components/Pane.tsx`; with the pane scrolled, each starts at its card's first row in view, so it
  ends at the card's bottom and what lies below takes its own clicks: hooks/ui/scrolled.ts; a scroll alone keeps the
  board as last laid out and only cuts a new window from it: hooks/laid.ts); a click on a card's title
  line or the border over it folds the card to that line, another opens it (every card: a dim ▾ or ▸ before its
  title; folded, the title line says the card's status (a queue "1 building · next: …", Errors "2 handled today", a lane its running stage), open it says none and the body does; ▲ ▼, Clear done and Notifications' Mark all as seen go while folded; every card is one `Card` that owns this: `hooks/ui/Card.tsx`; no Show or Hide; kept in the board's store for every session, `hooks/folds.ts`,
  `hooks/headclick.ts`, `hooks/foldsio.ts`; at first Errors, Notifications, Sessions and the Tools lane folded); a click in Queue, Bugs,
  the tools' Queue or Released selects it (its edge blue; one at a time): then the wheel over it moves it a row a step and the arrow
  and page keys move it, never spilling into the pane; a click anywhere else or Escape lets it go; buttons and the
  gate lie over the hit layers,
  Pause on each In flight card, the Tools lane's too (that runner only: Resume while you paused it, the card saying
  "Paused by you since 21:04"),
  Watch on each In flight card (a card of its own: its runner's Claude session, what it runs on, the last 12 steps, read
  only; live keeps each session's steps in <answer>.live; under its In flight card; Watch again closes it), Errors under Notifications (PR Watch's error records the errors loop triaged, see The queue runner: folded to one
  line, "3 handled today · 1 in progress", first "1 came back this week" when an error came back after its fix shipped
  in the last 7 days; open, newest first, each "HH:MM  severity  message" and under it what the
  triage decided and where it is now, "→ bug queued: <title> · building", "→ network drop, nothing queued · done",
  "… · fixed in v1.88.1 · done", in red "→ came back after v1.156.3: <title> · queued"; × on each finished one, `run-queue.sh errorwatch --clear-shown <id>`, and Clear done,
  `--clear-shown <the finished ids>`), and Sessions (the runners' and your pr-watch sessions, then a blue › line that opens the other Claude sessions on
  this Mac, the installed PR Watch's reviews and channels among them; a click on any name, lit under the pointer, opens
  it live in a Ghostty window; End on each asks first; Clean up on the title ends, after one question that lists them,
  your idle sessions whose name was not given by hand; a name Claude Code made up, like pr-watch-e0, shows the first
  words of the session's first request; the runners name their sessions by job with `claude --name`: pr-watch-build,
  pr-watch-bugfix, pr-watch-tools, pr-watch-docs, pr-watch-triage, pr-watch-doctor) and the log, opened by Sessions' Log. Two columns from 110 columns, each ending at its own height (no card stretches to the other's); narrower,
  a stage per line. On a calm week the Usage card is folded to its title line ("USAGE · 42.4 % · 2.4 % to spare · calendar 44.8 %", the gate's choice after it when it fits); a click opens the chart and "Builds may use", and another folds it (own fold "usage-calm"; not calm it opens by itself); under the calendar the week says "to spare", over it "ahead". In Ghostty (`TERM_PROGRAM`; `hooks/terminal.ts`; where Claude Code's daemon runs the session, `GHOSTTY_RESOURCES_DIR`, the block bars alone) the bars are block
  glyphs and the Usage card's week a chart from `run-queue.sh usage --series` (run while the pane is open, kept a minute in
  `state/.progress-series`; `specs/board-ghostty.md`), each day from midnight, a red line where the week runs
  out if builds use all the gate allows and a dotted line from now across to the calendar and up where it catches up (none when that comes after the run-out),
  each time on top of its line, the later one a row up when they would touch, each line named under the gate before
  "no pause from" (`hooks/weekmarks.ts`; `specs/usage-lines-accepted.png`), and the resume line in green, a gap (5 by
  default; its own box on the card, the gap and a switch) under the pause line: after a wait builds go on only under it
  (`state/gate-held.json`, usage --gate), and the zig-zag to where the week runs out: this week's usual pace (the median of
  its 15-minute steps with use), waiting at each pause for the resume line (`hooks/zigzag.ts`; with no gap or the switch
  off it rides the pause line, and no chart draws that part over the amber line); while builds wait now,
  that wait a thin green line from the dot to where builds go on, a green ring there, its time on top in green; in the Day view too in
  place of the last 3 h's pace, its "Week ▾" a dropdown (kept across reloads) whose Bar draws the one-row bar, its
  marks whole cells, with the chart's news in words under it ("runs out Fri 20:30 · catches up Fri 13:30 · builds run
  about 6 h, wait about 8 h", as under the bar in every other terminal; the API credit's $ bars and CREDIT row: "The API credit" below), and whose Day draws
  today every 15 minutes, from the reset's hour, with the zig-zag dotted and the resume line in green, and under it when
  builds pause at this week's usual pace, or while they wait till when ("Builds wait now, till about Thu 07:50 (in about
  18 h).") (`hooks/dayview.ts`, `hooks/daychart.ts`; `specs/usage-day-accepted.png`), and with the
  gate on a bar on now's dot at true size: what the running builds still need, then the next build's cost on top,
  green when it fits under the pause line, red when it waits, with a dotted line to a ring where builds go on, its time
  in the hour row and "next build fits" or "next build waits till 03:40" under the chart (`hooks/dayroom.ts`); every other
  terminal keeps the box-drawing bars and the one-row week, the chart's news in words under it. Links open on ⌘Click (`hooks/links.ts`): a release's
  version its GitHub page, an item's commit chip its commit page once pushed (pr-watch's origin), a queue item's title its spec, an error's
  message its record's link. Nothing moves with /config's reduced motion. One toast per session for
  a stop (either PR Watch runner), a failed test, a release, a tests job run that failed, an inbox file a runner could
  not apply (its queue.log line, the last day's), a new Stuck row or a build at twice its usual cost; each stays in the
  Notifications card until dismissed (a long one is cut with … to one row, and wraps whole under its text, the × on its first line, while the pointer is on it).
  Every cut line of the board does so on hover: In flight's title, Released's, Errors' and their → lines, the Queue's building row, Done's and Parked's rows (`hooks/components/rowhover.tsx`, its hit layer `hooks/rowhit.tsx`). Reads the runners' files itself every 5 s while
  open, every 30 s for the status line and the toasts (`hooks/reader/`, in the session: no Python process; run-queue.sh
  usage at most once a minute). A read that finds nothing new draws nothing; git answers are kept until the repo's HEAD
  or refs change (`hooks/reader/gitkept.ts`). The status line shows only while the board is open, or in a session named pr-watch-dev
  (`hooks/sessionname.ts`). `/progress` says the same read in named sections, one line per thing, with no Claude turn
  (`specs/progress-format.txt`: the time; what was released today, the last three in columns; Running now, a row each
  for Build, Tests, Tools and Bugs, and Errors when an error came back after its fix shipped this week; Needs your answer, the groom's asks and every parked item, each its question; Usage
  in one line; a section with nothing in it left out; a line at most 100 columns). Only where the board runs; it remembers the time of the look,
  `state/.progress-seen`; `--peek`, `--all`, `--since <ISO>` as `run-queue.sh progress` takes them (with `--all` or `--since`,
  Released counts from then). Only in
  interactive sessions in the pr-watch clone or pr-watch-tools or a folder under them (`hooks/places.ts`; never
  pr-watch-dev or ../pr-watch-work/tools); there /devboard names its session pr-watch-dev
  (/rename, so other sessions' messages find it; never as a session starts; a name given by hand stays). The place is
  where the session started, so a shell cd or a reload of the board keeps it. When another live session has the name, the pane asks first: Yes stops that session and
  takes the name, No closes the pane (`hooks/sessionname.ts`, `components/TakeOver.tsx`). Code (TypeScript, 1.9.4): `hooks/register.tsx`
  the hooks (reads, timers, the pane, what each button does), `hooks/input.ts` the pane's clicks, keys and gate box,
  `hooks/dropdownio.ts` what opens and shuts a dropdown, `hooks/laid.ts` the board as last laid out, kept while only
  the scroll changes, `hooks/components/` one TSX component per part of the board,
  `hooks/ui/` the pieces they share (Line, Card, the hit layers, the dropdown), `hooks/model.ts` the read as a type, `hooks/statefiles.ts` the runner's state files as it writes them
  (shared with the runner's TypeScript, `runner/ts/`); `hooks/reader/` the read itself, a file per part (the runners'
  lines, their processes and builds, the item in flight, the lists, releases, usage, sessions and their cost, the
  tests job, the tools, the stop, the errors, Stuck, which "default", the suite log; `progress.ts` puts it together,
  `words.ts` lays it out for /progress: `running.ts` its rows, `needs.ts` its questions, `parked.ts` what a parked
  item asks; `items.ts` reads a list's items as `runner/ts/queuefile.ts` does, a title that runs onto its next line
  too), through one Io register.tsx makes from `$` (`reader/io.ts`); `progress.mjs` the
  same read by node (`--peek`, `--json`, `--since`, `--all`, `--log`, `--tests-job`, `--gate`); a read
  given whole in the file `DEVBOARD_READ` names is drawn instead (the tests, preview.mjs); `tsc -p devboard` checks
  it. Try it: `claude --plugin-dir
  dev/devboard`; its checks in one: `devboard/check.sh` (its tests, `claude plugin test`:
  `tests/*.test.ts`, each with 30 s to run on a busy Mac, `tests/test.ts`; `tests/kit.tsx`, the reader's in
  `tests/reader-*.test.ts` on a made-up world, `tests/world.ts`; `tests/writing.test.ts`, no sentence over 25 words
  on the board, `tests/sentences.ts`;
  the type check, `tsc -p devboard --noEmit` with TypeScript 7 (a clone has no `.claude-plugin/types/`, which Claude
  Code writes on load: the check then copies `devboard/plugin-types/` there); the plugin check; the Python and bash parts'
  `python3 -m unittest discover -s tests -p 'test_*.py'`; the runner's parts in TypeScript, `node --test
  runner/ts/tests/*.test.mjs`; `strings`, PR Watch's check for personal and company strings, `../tests/strings.sh`, which
  `git-hooks/pre-commit` runs on every commit too and `setup.sh` points git at; name some to run only those). Each test part runs with a temp folder of its own: a
  process or a folder it leaves there fails the run, named, and is stopped or deleted (`devboard/leftovers.sh`); the
  tests end what they start, also when they fail (`runner/ts/tests/tempdir.mjs`, `homekit.mjs`). Before them, once
  a day and only online, it updates tsc to TypeScript's latest release (never mid-check; `state/.tsc-updated`); a
  failed type check names the TypeScript version; `preview.txt` shows it as text (`node
  preview.mjs <json> <columns>`, which draws it through `claude plugin test`). Spec: `specs/devboard.md`.
- `run-queue.sh queue-add <name> <item file> [--lane app|bugs|tools|tests|rust]` (`runner/ts/tools/queue-add.mjs`): puts a new item in its queue at the place the
  queue rule gives it (`--dry-run` prints the place only). Every lane (`app`, `bugs`, `tools`, `tests`) writes a pair in `dev/queue/<lane>/` (`<id>.json`, its text in `dev/queue/items/<id>.md`; the text it takes is still "**title** *(S · kind)*"), committed and pushed
  on the `queue` branch at once (the size tag needed, the queued time written, an item with the same title refused as "already
  queued as <id>"); another lane than the four is refused (exit 2). A file left in `inbox/tools/` (sessions still write there) is taken
  through it by the tools runner at each pass, before the groom, and moved to `inbox/tools/done/` (`<name>.failed` when refused,
  its why in queue.log). All four lanes now live in `dev/queue/<lane>/` (2026-10-26, parts 3 and 4): the
  place is counted on the lane's item files in `dev/queue/<lane>/`. An item file the runner's apply cannot
  read (a number before its bold title, no bold title first) is refused with why; a "- " before its bold title, as a
  queue line begins, is dropped. A bold title ends at a `**` that follows no space, as in Markdown, so a title may hold
  "- **" (the runners and the board read it the same: `queuefile.BOLD`, `reader/text.ts` BOLD).
- `pictures/mock.py <folder>`: a mockup sheet from `<folder>/body.html` (+ `extra.css`) with the dashboard's real styles and
  icons, shot by headless Chrome at 144 dpi and opened (`--width`, `--height`, `--theme`, `--no-open`). The styles are
  put together as the page's server does (`pictures/pagecss.py`: common.css inside the page's `@layer base`, then each
  part's styles), so a mockup of a part looks like the part: its links, its buttons.
- `run-queue.sh side-by-side <built.png> <mockup.png> --out <picture.png>` (`pictures/side-by-side.mjs`): the built part next to its accepted mockup,
  in one picture, each at its real size and named ("Built", "Mockup", its file and width). A 144 dpi picture counts as
  a 2x shot (`--built-scale`, `--mockup-scale` for a 2x shot with no dpi). A look build no longer makes one
  (2026-10-23: the maintainer checks the look in the app); old ones stay in `tests/looks/`. The picture is refused while either half shows a real word, each named with
  its half; `--blur-built` blurs the built half's instead. The maintainer, 2026-10-08: "I like the mockup style it's cleaner, more modern".

- `pictures/panel-states.py [--variant NAME=FILE.js] [--only 1,2] [--no-now] [--rows N] [--out DIR]`: the real menu-bar panel
  in every state of its top line as one sheet (sandbox + headless Chrome, no tokens); variants are JS files run on the
  page, one column each next to "Now". Run from a pr-watch folder.
- `pictures/page-shots.py <out> NAME=PATH[|JS] … [--width] [--height] [--clip x,y,w,h | #selector] [--open]`: screenshots of any
  page of the sandbox app after its first read, with optional JS run on it first.
- `runner/rebase-resolve.sh <worktree>`: finishes a stopped rebase whose conflicts are only docs pictures (main's kept); the
  runner calls it, and for any other clash `rebase_fix` (`runner/ts/rebase.ts`) starts one short session that settles it
  (a parse check of what it resolved, no test run: the tests job tests each release).

Automate what repeats (the maintainer, 2026-10-02: "if your doing something multiple times, the same thing with
configurable variables, then it can be code instead of ai, saving the tokens"): a step done by hand twice becomes a
script here (or a pr-watch command, when it runs inside a review pass).

Rules: check `run-queue.sh usage` before each build; a build starts only when there is room for it under the pace line
plus the gate's points (0 by default): the week's use, what the builds running in the other runners still spend and
its own expected cost together at or under it; it never waits in the last 12 h before the weekly reset (`run-queue.sh usage
--gate --cost --running`, its points in `state/gate.json`; the figures from the dev board's own read,
`runner/ts/gateask.mjs` and `devboard/hooks/gateroom.ts`, so the board's pause line and the runners never differ; the
runners ask one at a time, and one the gate lets go leaves a claim on its item in `state/.gate-claims.json` that the
others count until its build shows, at most an hour; a board read that fails is said in queue.log;
the maintainer, 2026-10-07: "a pacing mechanism, so that we could stretch the use of claude for the whole week", and
2026-10-13: "yes" to room for the next build, counting the running ones: with the week alone, all three runners
started the moment use dropped to the line and their builds pushed it back over; it replaced "no pause from 100 −
points % of the week", which replaced 15 % ahead and a 4 %-a-day cap). A build that waits says so in queue.log
("Build waits for room: ... Room about 02:10"), the board "waits for room · about 02:10". The pace line runs from the week's start to its reset; after a refill (the week's % drops with
the same reset time) it starts again from the refill, kept in `state/usage-refill.json`; report
each build's cost when it ships; a new Claude session every 2–3 queue items (long sessions cost more per reply).

Builds may use (the maintainer, 2026-10-15: "maybe a dropdown with usage modes ... put them together somehow
beautifully", then "yes" to `mockups/usage-onemode`; `specs/board-ghostty.md`, "Builds may use"): `"mode"` in
`state/gate.json`, set on the Usage card's one row, "Builds may use [the whole week ▾]". Only builds wait; the
maintainer's own sessions and PR Watch's never. Eight choices; each keeps its own numbers (`points`, `gap`, `resume`,
`budget` 40, `keep` 20, `keep_day` 8, `rate` 5, and the curves': `start` 5, `under` 5, `pause_start` 2, `corner` 1,
`free_day` 5, `free_hour` 17), so a switch back finds them:

| Choice | `mode` | A build waits while … |
| --- | --- | --- |
| auto | `auto` | the builds' own use is over their curve (`usage/curve.ts`): 0 at the week's start (or a refill), climbing `start` % a day, turning into the calendar less `under` % with a rounded corner (`corner`); from `free_day` at `free_hour` (this Mac's time, Fri 17:00) to the reset the curve is 100 %, no limit; or the week would pass 100 %; no override and no last-12-h exemption |
| auto (daily) | `auto-daily` | what auto was before the curve: the builds' own use is over their line of the day: from their use at the day's start up by (100 - the week then - the learned work day × the work days left, today until your usual end of day) % over the time to the reset; or the week would pass 100 % less that kept share; no override and no last-12-h exemption ("builds wait until Mon 08:00" when nothing is left). Its line is kept in pieces: each recalculation (the day's start, or the learned work day changing mid-day) starts a piece from where the line stands then, and the line before it never moves (`usage/pieces.ts`, `state/gate-pieces.json`, drawn by the charts) |
| the whole week | `whole` | never |
| all but my work days | `workdays` | the week, the running builds and its cost are over 100 % less `keep_day` × the work days left |
| all but a fixed share | `share` | the same, less `keep` |
| up to the calendar | `calendar` | the week is over the pause line: 0 at the week's start (or a refill), climbing `pause_start` times the calendar's pace, turning into the calendar plus `points` with the same `corner` (`usage/curve.ts`); then until it is `gap` points lower (the resume line); never in the last 12 h |
| their own budget | `budget` | the builds' own use is over their line: 0 at the week's start (or a refill) to `budget` at the reset; or the week would pass 100 %; never in the last 12 h |
| their own rate | `rate` | the builds' own use is over their line of the day: from their use at the day's start (the reset's hour) up by `rate` % a day; a quiet day is not carried over; same exceptions |

Auto has five boxes: `start`, `under`, `corner`, `free_day` (1 Monday to 7 Sunday) and `free_hour`; the calendar two more, `pause_start` and `corner`. A corner of 0 is the plain max and min. The curves' numbers are the same in `usage/curve.ts` and the board's `hooks/curve.ts`, one fixture for both (`devboard/tests/curvecases.ts`). Auto (daily) has no number box. Its work day is the maintainer's average of the last 28 whole days before today, Mon-Fri, from
their own sessions and PR Watch's (never the runners'), in % of the week; worked out once a day (`usage/workday.ts`,
kept in `usage/usage-workday.json`), `keep_day`'s 8 until there is one. It also learns your usual end of day (the maintainer, 2026-10-27: "drop at my usual end of day"): over the same days, the hour by which 90 % of each day's own use is done, averaged, kept beside it as `end`; 18:00 until there is one. A runner session whose `.txt.sid` is older than
the runners' look-back counts as the maintainer's, so the average can come out high.

Work days: Mon-Fri; counted are today, when a work day and before your usual end of day (above; 18:00 until learned, for workdays too), and each work day after it whose date is before the reset's
date (the reset's own Monday never counts; Sat and Sun keep 0). Kept = the per-day share × those days, at most 100
(the maintainer, 2026-10-15: "keep an eye on the usage, I want at least 20% left for my work"; measured that day: their
job work takes 37-46 % of a full week, 7.6 % a work day on average). Workdays and share hold whatever else is set:
today's override and the week's last 12 h too; both charts draw their line in red, as a staircase: one step up at each work day's end (`hooks/keepsteps.ts`). A `gate.json` from before the
choices maps once, by the board's `hooks/reader/gatemode.ts` `modeOf` (`usage/budget.ts` takes it from there): `"mode"` valid:
that; `"budget"` a number: budget; `"on"` not false: calendar; `"keep"` a number and `"keep_on"` not false: share;
else whole. The file is not rewritten; the board's first write adds `"mode"`. The runners' sessions are those whose
ids the runners write in `sessions/*.txt.sid`, their agents too (`usage/builds.ts`, the same rule as the board's
`hooks/reader/shares.ts`). The two own-line choices are one line from a start point at a slope (`usage/budget.ts`
`lineFrom`, the board's `hooks/gate.ts` `ownLine`).

## The queue runner

`run-queue.sh start` works through `dev/queue/<lane>/` in tmux (`tmux attach -t pr-watch-queue`), one item at a time:
the usage gate; what ../pr-watch-work/dev has uncommitted goes on a branch `stopped/pr-watch-dev-<time>` ("kept what
pr-watch-dev had uncommitted: branch ..." in queue.log; found 2026-10-09: an earlier build's leftovers stop the next
one), then a fresh headless session builds and commits the first item there (prompt: `runner/prompt.md`; before its commit it runs `run-queue.sh sonar-check`, see SonarQube
below, and fixes the issues it added) and ends
with `READY <sha>`; the script (no tokens) checks that the item's changed Python and
shell scripts parse (`syntax_check`, `runner/ts/syntax.ts`, from git, seconds; each file from a temp file, its parser
killed after 60 s, `runner/ts/parsefile.mjs`: a file that timed out is checked once more, a second timeout stops the
ship with "the parse check timed out on <file>" and no fix session); when the item changed README.md or docs/, PR
Watch's own `tests/run.sh test_docs` runs on it in the fix folder too (`runner/ts/docs.ts`, seconds: the README stays
short, every link lands; "<sha> passes test_docs" or "fails test_docs", its log `sessions/docs-<sha>.log`; found
2026-10-09: three builds each added a README line and test_docs failed only after the release); a feature build (lane app) is
also checked to be fully covered by its own tests (`runner/ts/covered.ts`, `coverworld.mjs`; the maintainer, 2026-10-26: "no
feature build goes untested (fully)"): a commit that changes code in `bin/` or `dashboard/` must change or add a test file,
run each changed Python line in those tests (Python's own `trace`, a recorder in each test process; code a test runs in a
sandbox's own process is not seen) and have each changed `dashboard/ui/` component named by a changed test; "<sha> is not
covered by its own tests: <path:lines>" starts a fix session, bug and tools builds are not checked; each check that
fails gets one fix session, then the item parks; it pushes; a Queue or Bugs item is released at once ("released vX.Y.Z" under its "pushed" line; the maintainer, 2026-10-23: "tests go along but don't decide the release"), no suite runs first; a tests-runner push only pushes and goes out with the next release, or the watchdog's cut once a tag is 3 h old (`cutDue` in `release.ts`; `run-queue.sh release` cuts at once); a README picture that fails is logged and the release goes on; a failed release tagged on origin since starts no doctor ("since released"); a cut only when a file the app ships changed since the newest tag (`releasefiles.py` `shipped`: not `tests/`, `dev/`, `plugins/`, `.github/` or the development docs), else "nothing to release: no file the app ships changed"; a bugs push bumps the patch, a features push the minor, both in one cut the minor (`state/.release-kind`; the maintainer, 2026-10-26: "Lane rule + cut check"), an **Added** decides only a cut by hand; tests and tools builds write no CHANGELOG section (`ship-docs` refuses it); a cut
that another push moved main under is cut again at the new head, 3 times at most, "main moved during the cut: cut
again at <sha>"; a failed cut's log is kept as `sessions/release-<version>-failed-<HHMM>.log`, named in its "failed"
line): shipping never waits for the full suite. The tests job (tmux `pr-watch-tests`, started by `start`; the
maintainer, 2026-10-06: "tests can be a separate parallel job on the release tag or something, and you can add
bugfixes to the queue later")
tests each new release tag in ../pr-watch-work/test, one at a time (a newer tag waits; the tags in between are covered by
it). Each release runs the tests of the files changed since the last tag tested (the maintainer, 2026-10-13: "yes" to
"test only what changed on each release with the full suite nightly"): git's changed files, mapped by PR Watch's own
tests/changed.py (a file it maps to no test: every test; git that cannot tell: every test), test_pages.Pictures left
out (the README pictures, 159 s), a test file the release deleted left out; none covered: passed, nothing run. A
run's failures are queued at its end whatever release is newest (a run takes ~50 min, a release comes every ~10-30:
waiting for the newest one queued nothing); the next run counts its files from it. A queued failure leaves the queue
like any item: its build fixes it and the runner moves it to Done; a test queued already is said, not queued again.
Once a night, from 02:00, the full suite, the
pictures in it: on a new release, or on the newest one when none came (`state/.night-ran`: when the last one ended;
`runner/ts/testpick.ts`, `pickworld.mjs`). It reruns the failed tests 4 at a time, puts those that pass then in
`state/flaky.log` and queues each real failure as an S · bug item ("<test> fails on vX.Y.Z", at most 8 new ones per run: a test queued already takes no place;
`runner/ts/bugitems.ts`). A release it cannot check out stays untested and is tried again at each look, said once
("tests vX: no checkout, trying again: <what git said>"); an index.lock there that no git holds, older than 10 min, is
removed and the checkout tried once more (`runner/ts/checkout.ts`). Its state, for the devboard:
`state/tests-job.json` (written by `runner/ts/testsjob.ts`, with each run's kind: changed or nightly); the last tag tested: `state/.tested-tag`; `stop-tests`
ends it. The build prompt carries WORK.md's Tests section, pasted by code (`runner/ts/testrules.ts`); DECISIONS "Tests" has the table per lane.
After each run, passed or failed, the tests job scans origin/main with SonarQube once (the maintainer, 2026-10-24: "run
sonar before every release"; `runner/ts/sonar.ts`, `sonarworld.mjs`), after the release is counted, so a scan never holds a
release; the same main is not scanned twice, and a ticket session that waits for the Mac skips it. Docker or the server
down: one line in queue.log ("sonar: skipped, Docker not running"), never a failure. The first scan only sets the baseline
in `state/sonar-seen.json`: what is open then is never queued. Later, the reliability or security issues not in that file
become one S · bug item per lane ("SonarQube: N new findings on vX.Y.Z.", grouped by file, a line each with rule, line and
message; the lane is the tools for a file in dev/, else the bugs; nothing under dev/specs/ or dev/mockups/, which the scan
leaves out too), and their keys are kept for good, so a reopened issue is not queued again; an item the queue refused is
tried at the next scan. A false positive a build names in its commit message ("Sonar false positive: <rule> <file>:<line>,
<why>") is marked false positive on the server, with the reason as a comment, and never queued. Maintainability is only counted. The Tests heading says it: "SonarQube: 3 new queued, 412
maintainability", or "SonarQube: skipped, Docker down" (amber; so is "scan failed").
Also after each run, the tests job checks the bundled third-party files (the maintainer, 2026-10-27: "Queue it";
`runner/ts/vendored.ts`, `vendorworld.mjs`): `dashboard/vendor/VENDORED.json` lists each file's library and version
(a test fails for a file not listed), OSV-Scanner reads that list, and a known hole becomes one S · bug item with the
library, version, fixed version and advisory. No OSV-Scanner: one line in queue.log, never a failure.
The runner is TypeScript, run by node (`specs/runner-typescript.md`, moved in 8 steps while it ran, done 2026-10-07):
run-queue.sh and runner/tools-runner.sh are a few lines that hand their arguments to `runner/ts/cli.mjs`
(`runner/ts.sh`'s `run_node`: the first node that runs `.ts` files, 22.18 or newer, on PATH, else Homebrew's, else
nvm's newest; devboard/check.sh finds node the same way). Bash stays node's parent, so the board
still finds `run-queue.sh <command>` in ps. No node: said in queue.log, nothing runs. Each part is a pure `.ts` file
that decides, given a world; the `.mjs` beside it reads and writes for real. The runner's folders come from where it
is, $HOME and the lane, LANE (`runner/ts/world.mjs`'s `folders`). The whole dev side is TypeScript since 2026-10-23
(DECISIONS "The dev side is TypeScript"): its tools, each `runner/ts/tools/<name>.mjs` with a `main`, run as
`run-queue.sh <name> <args>` by hooks, skills, prompts and by hand, and by the runner's own `.mjs` through `world.mjs`'s
`tool()` (cli.mjs loads only that one file; a tool never takes a command's or a part's name). The only Python left is
listed in `specs/ts-kept.txt` (the pictures that drive PR Watch's own Python, and their tests); `devboard/check.sh
readers` fails on any other `.py` under dev/. run-queue.sh's commands: `runner/ts/commands.mjs`;
the parts alone, by hand (`node runner/ts/cli.mjs <part>`: tests-state, queue-flakes, session, ready, nap, hold,
docs-day, replay, fix-tree, watch-look; the groom session is the tool's, `run-queue.sh groom <queues|tools>`): `runner/ts/parts.mjs`. A wrong call says how (exit 2); node
failing says its error in queue.log in one line, never a traceback (a loop's: "stopping: the loop failed in node
(<its error>)", so the watchdog's doctor looks). In `runner/ts/`: the switches, start, stop, pause, resume and
status (`control.ts`, `controlworld.mjs`; the tmux sessions in `tmux.mjs`), the restart (`restart.ts`), Stop and Start
(`stop.ts`, `stopworld.mjs`), the watchdog (`watchdog.ts`, what went wrong `trouble.ts`, the doctor `doctor.ts`,
`watchworld.mjs`; the flow look, `flow.ts`, `flowlook.ts`, `flowworld.mjs`; its lanes and their stuck rule are the board's too: `devboard/hooks/reader/watchlanes.ts` (every name of each lane is in `devboard/hooks/reader/lanetable.ts`, the one table the lane lists read),
`lanehang.ts`); the build loops (`buildloop.ts`, the
inbox, the first item and the save in `inbox.ts`, `buildworld.mjs`; the tools runner's `toolsloop.ts`, `toolsland.ts`,
`toolsworld.mjs`; what both do at each pass, `pass.ts`); one Claude session and its waits (`session.ts`, `waits.ts`,
`hold.ts`; `sessionworld.mjs`, `waitsworld.mjs`, `lockworld.mjs`: claude and live (`tools/live.mjs`) side by side under node,
claude's pid in `<answer>.pid`; nothing on the maintainer's screen, `screen.ts`: every session's prompt ends with the
rule, no window, no app, no `open`, no osascript, never /tmp, and `run-queue.sh screenguard` (`screenguard.ts`), a PreToolUse hook given
with `--settings`, refuses a Bash or Monitor command that names NSWindow or NSApplication, or runs open or osascript); the shipping (`ship.ts`, `syntax.ts`, `push.ts`, `release.ts`, `rebase.ts`,
`park.ts`; `shipworld.mjs`: the ship lock holds node's own pid, so a node that died lets go, and who holds it and
what for, `<lock>/for`: "the bug runner: release v1.154.3"; one that waits says so once in queue.log; `parsefile.mjs`: one
parse, 60 s at most); the tests job
(`testsloop.ts`, `testpick.ts`, `checkout.ts`, `suite.ts`, `bugitems.ts`, `testsjob.ts`; `testsworld.mjs`, `pickworld.mjs`: tests/run.sh never sees
the runner's folders; `gitlock.mjs`: an index.lock's age and whether a git holds it, by lsof); the errors loop
(`errorsloop.ts`, `errorsworld.mjs`); the groom after an add (`groom.ts`, `groomworld.mjs`); the daily docs sweep
(`docsweep.ts`, `docsweepworld.mjs`); the
fix session by hand (`fix.ts`). Node failing in a loop (`untilstop.ts`): the tests job and the errors loop say it once
and try again every 2 min (Stop ends that wait; what the errors loop was triaging comes again); a build loop stops,
said ("stopping: the loop failed in node (<its error>)"), so a half-built item never builds twice. The item being
shipped ships beside the next build in a node of its own (`node runner/ts/cli.mjs ship <sha> <answer file>`: a session
of its that started is never run again). The queue is the folder `dev/queue/<lane>/`: a pass puts the inbox's items into it and
makes no commit on main (until 2026-10-27 a pass pushed a "WORK.md: queued ..." commit to main alone before its build).
An item built twice that comes a third time unchanged stops it: "no progress on … twice" (`pass.ts`'s tries).
Unchanged means its whole text, title and body, in the queue folder (`inbox.ts`'s stateOf; the tools runner: the
item's file). A part built writes "Part N built" in its item, so each part counts from 1 again (2026-10-08: the
one-look item stopped the runner after two parts). The build prompt also asks for "Built in <N> parts" in the item and
"<title before its colon>, part N: <what>" as the commit's subject: the dev board reads them.
The state files it writes are described once, in `devboard/hooks/statefiles.ts`: the board's reader reads them with
the same types.
`tsc -p devboard` checks the `.ts` parts in `runner/ts/` too (the `.mjs` files, plain JavaScript, it does not).
The errors loop (tmux `pr-watch-errors`, started by `start`, `stop-errors` ends it; the maintainer, 2026-10-06: "why
isn't it auto handled by the main job ... orchestrator") handles PR Watch's new error records and the runners' own red errors (a stop, an inbox file not applied, a Stuck row:
`runner/ts/runnererrors.ts`, read from the board's `progress.mjs --json --peek`; their bug goes to the tools lane,
`queue-add --lane tools`): every 2 min, unless
paused or the health check is red, `run-queue.sh errorwatch --take` (`runner/ts/errorwatch.ts`; through `pr-watch-ctl.sh errors --json`: new or
failing again, open, at most a batch per 10 min). A batch gets one short `triage` session (`runner/ts/session.ts`,
so Pause, a network drop and the cost line work as for the others): a PR Watch defect becomes an S · bug item
(`queue-add --force`, unless the Bugs list or inbox/bugs has it: "already"), a network drop or a known passing thing
queues nothing, and each outcome goes to `errorwatch --outcome` (`state/errors.json`, `runner/ts/errorstore.ts`).
An error whose fix shipped already is "back" (the maintainer, 2026-10-12: "not fixing the same thing over and over
again"): the triage finds the fix in CHANGELOG.md's release notes, by title and cause, and `errorwatch --back`
checks that the error happened on that version or later (`runner/ts/cameback.ts`: the record's version, else the one
PR Watch's actions.log says was installed then), opens the item with "Came back after <fix's title> (vX.Y.Z), commit
<sha>", queues it and records kind back; an error from before the fix stays "already" or "known". /progress says
them in one line under Running now, "Errors  1 came back this week, after v1.156.3: <title>".
After READY the records are acknowledged in PR Watch (`errorwatch --settle`, through `errors-ack`; one with no
outcome comes again) and the dev chat hears one line for each (`errorwatch --lines`, `tellSession`); otherwise they come again in the next batch. Its queue.log lines start "errors: ". The dev
board's Errors card shows each record, what the triage decided and, for a bug, where it is (queued, building,
shipping, fixed in vX.Y.Z, parked or dropped, from the bug runner's lines). An item the triage queues names its
error record ("Error record: <id>", added by `queue-add`) and its build's commit names it too ("Error <id>"): a
commit on main naming the record ends it "fixed in vX.Y.Z" under any title, and a queued item gone from the
item files (the inboxes, `dev/queue/<lane>/`, `parked/`), by title and by record, says "dropped" (the board's `reader/landed.ts`).
Session settings (2026-10-06, the maintainer: "it's the model and effort for the spawned sessions for build test and
so on"; specs/session-settings.md): each session the runner starts (build, fix, rebase, doctor, triage; the bug runner
and the tools runner their own) reads its lane's settings from `state/sessions.json` (one writer, `run-queue.sh set-setting` under a lock, used by the dev board's presses and the runner's source switch; `run-queue.sh settings`, `runner/ts/settingsline.ts`) as it
starts and keeps them to its end: `--model` and `--effort` (none for default: Claude Code's own); with workflows on, a build's prompt
allows one workflow, for its review step only. No session may set a wakeup or a timer (`--disallowedTools`
ScheduleWakeup, CronCreate, CronDelete): `claude -p` stays up until a wakeup fires, so the runner waits for nothing
(found 2026-10-10: a build said READY at 23:57 and was still up at 00:14). Each starts with `--strict-mcp-config` and an `--mcp-config` of the user's MCP servers without SonarQube's (it pulled a docker image per session and made macOS ask "node would like to access data from other apps"; 2026-10-24). What it runs on is in
`sessions/<answer>.how` (Watch's header; its first line starts with its stage, "build · opus · high · workflows off";
its lane on a second line, the runner whose own Pause holds it on a third; a build that follows plan sessions or failed
builds names their answer files on a fourth and a fifth, for what the item cost: `run-queue.sh buildcost`, the board's
`reader/buildcosts.ts`) and at the end of its queue.log line ("· opus · xhigh · workflows off"); the model and effort Claude
Code started it on, from its init event, in `sessions/<answer>.model` and `.effort` (`runner/ts/tools/live.mjs`), for the dev
board's "default (Opus 5.5)" and "default (xhigh)".
Plan and build (2026-10-15, the maintainer: "those lower models can be good with a good plan, and faster and cheaper";
specs/plan-build-split.md): each lane has a plan line (default Opus) and a build line (default Sonnet), the effort "by
size" (S medium, else high). For an item of size M or larger a plan session (`runner/prompt-plan.md`, label `plan`, the
plan line; the doctors, triage and groom use that line too) writes the plan to `state/plans/<id>-<slug>.md` (removed when its item ships or is parked) and the
build session (the build line, also fixes, rebases, docs sweeps) follows it, test first (`ts/plan.ts`, used by
`ts/buildloop.ts` and `ts/toolsloop.ts`); an S item has no plan session. A build that finds the plan wrong ends
"plan wrong: <why>" and gets one more plan and one more build. A build or fix that fails (FAILED, PARKED or no result;
`ship.ts`'s and `toolsland.ts`'s fix that leaves its check failing too) gets one more session on Opus, high, in a clean
folder, then today's path (stop, park); none when it ran on Opus already or ended "cannot check here: <why>" (the bug lane parks it with the why). The review subagent of an M, L or XL item runs
on Opus, high. The tools runner's In flight row says "planning", then "building" in its note.
The runners yield to ticket work (2026-10-21, the maintainer: "ticket flow never waits on the dev pipeline"): PR Watch's
`pr-watch-ctl.sh mac-waits --json` lists the ticket sessions that wait for the Mac (`runner/ts/macwait.ts`, read in
`macworld.mjs`; polled every 10 s). While one is listed no runner starts an item, a Claude session, a check or a release
(`waits.ts`'s `ready`, `ship.ts`, `release.ts`, the tools runner's check), and the tests job starts no run; a step under way
finishes. queue.log says once "holds: API-4817 waits for the Mac since 13:17", then "goes on: no ticket waits"; the board's
runner rows say "holds: ..." and the watchdog counts no hold as stuck. The tests job's running suite is stopped (its process
group gets TERM, KILL after 10 s; the same TERM when the job itself ends), ends as "yielded" (no bug items, no tested tag) and runs again once no one waits; a
builder's module run is left alone (tests/run.sh holds by itself). A PR Watch without the word counts as no wait, said once.
A real failure gets one short fix session. `run-queue.sh stop` stops the four runners after their current items
(`stop-bugs`, `stop-testfix`, `stop-tools`: that one only);
`stop-all now|after` is the dev board's Stop (below);
`restart` stops each runner that runs after its item and starts it again at once (new runner scripts; one that does
not run stays as it is, one you stopped after its item stays stopped; the watchdog at once, and the tests job if it is gone; one that runs starts again by itself on new files after its run, as the watchdog does); `start-tests` starts the tests job (the board's Start on its card); `release` cuts main's head as the next release; `status` shows the log; `ship <sha>` / `push <sha>` do the second half by hand. Log: `state/queue.log` (one line per step, with each
session's cost); each session's answer in `sessions/`.

## SonarQube

- **The server**: SonarQube Community in Docker, http://localhost:9000, project `pr-watch` (`sonar-project.properties`).
  Start it once and it stays: `docker run -d --name sonarqube --restart unless-stopped -p 9000:9000 sonarqube:community`.
- **The sonar CLI**: `~/.local/share/sonarqube-cli/bin/sonar`, linked as `~/.local/bin/sonar`. Claude Code reads no
  .zshrc, so without the link the sonarqube MCP server and the secrets hooks find no sonar (2026-10-24).
- **Its login** is under http://host.docker.internal:9000, never localhost: the MCP server runs in Docker, where localhost
  is its own container. That name needs `127.0.0.1 host.docker.internal` in /etc/hosts, a sudo step you run:
  `echo '127.0.0.1 host.docker.internal' | sudo tee -a /etc/hosts`. Then `sonar auth login --server
  http://host.docker.internal:9000` and `sonar integrate claude --non-interactive`.
- **`sonar-up.sh`** runs first in every scan: a stopped `sonarqube` container is started and waited for (up to 3 min;
  queue.log: `sonar: started its stopped container`, nothing on the board). Only Docker down, no container, a start that
  fails or a server not up after 3 min exit 3 with their own plain line.
- **`sonar-rescan.sh`** scans origin/main and prints the open counts and the quality gate. The scanner runs on the Mac
  (`@sonar/scan` 5.0.2 through npx, with the node the runner finds, 22.18+; it fetches its own Java once): the Docker
  image is amd64 only and its emulated Node died in the JavaScript/TypeScript part. `--quiet` only scans (what the
  tests job runs); exit 3 means Docker or the server is down, 1 that the scan failed. A failed scan prints its first
  ERROR line, then its last 5 lines (20 when there is no ERROR line); queue.log keeps the first ERROR line
  (`sonar: failed, …`). The scan's copy gets the plugin types its tsconfig files need, and the JavaScript/TypeScript part
  is given 4 GB (`sonar.javascript.node.maxspace=4096`). A full scan takes about 3 minutes.
  Its options for a build's check: `--project <key>` (default `pr-watch`), `--dir <path>` (scan that folder, no fetch) and
  `--only <a,b>` (just those files). A killed scan stops at once and revokes its token at once.
- **`run-queue.sh sonar-check <worktree>`** is a build's own look before its commit (the maintainer, 2026-10-24: "would be
  nice to ship releases without sonar issues"; `runner/ts/sonarcheck.ts`). It scans only the changed code files (.py .js
  .mjs .ts .tsx .html) into a throwaway project `pr-watch-build-<branch>`, deleted after, within 3 minutes. An issue is
  new when its rule, file and line hash are not open on `pr-watch`. It prints one line per new issue and a last line:
  `Sonar: clean`, `Sonar: N new`, `Sonar: clean (no code)` or `Sonar: skipped, <why>` (Docker or SonarQube down, a scan
  error, the time limit). Always exit 0: it never stops a build.
- **`state/sonar-seen.json`**: every issue key queued or in the baseline, and the commit last scanned.
- **`setup.sh sonar`** does the link, and prints what is left by hand: the CLI, the hosts line, Docker, the server, the
  login. It runs no sudo and no login.

## The API credit (2026-10-21)

Each runner picks its source (the maintainer, 2026-10-25: "global and granular control over usage sources", "make sure it
works like a radio button"): on the dev board's SETTINGS card, each runner's box has a line "source" with a radio,
subscription, API credit or cloud, exactly one picked; `run-queue.sh source <runner|bugs|testfix|tools> <subscription|api|cloud>`
does the same, and `state/sessions.json` keeps the pick in the lane (`"source"`; a lane from before the sources reads
`"cloud": true` as cloud, anything else as the API credit). Two master switches at the card's foot, a line each, gate the
sources for every runner (the maintainer: "Global is a master gate", "Separate switches"; the subscription has none):
`API credit ● on  $3.40 spent · Billing ↗` and `cloud ○ off  Usage ↗`. A master switch off means no runner uses that source:
each runner keeps its pick, shown dim with " · off for all: subscription", and its sessions run on the subscription
meanwhile. `run-queue.sh api-credit on|off` (the file `state/api-key.on`) and `run-queue.sh cloud on|off` (the file
`state/cloud.on`) are the master switches; `run-queue.sh settings <lane> --source` says what a runner's sessions run on
now, `--cloud` says on while that is cloud.

A session of a runner on the API credit gets the key from the keychain (item `pr-watch-api-key`) and runs on the Console
credit; any other runs on the subscription. When the credit runs out (the maintainer, 2026-10-22: "yes, queue the
fallback"), the first session that is refused takes `state/api-key.on` off, queue.log says once "API credit used up: back
on the subscription", pr-watch-dev is told the same line, and that session goes on at once on the subscription: nothing
is parked or stopped. The NOW card's title line says "on the API credit" only while every running runner is on it.

The API credit line shows the dollars: `state/api-credit.json` keeps the sum of each keyed session's `total_cost_usd` since
the switch went on, all runners together, and nothing else: no balance, no "of $200", no end date (the maintainer,
2026-10-24: "you say left of 200, how do you know that it's 200?": nothing here can read a balance). The real balances are
on the pages the links open: "Billing ↗" the Console's billing page (`platform.claude.com/settings/billing`), "Usage ↗"
claude.ai's usage page (`claude.ai/settings/usage`; a cloud session reports no cost back). When the fallback takes the file
off, the line says "used up at 14:02: back on the subscription · Billing ↗".

The record also keeps each keyed session's time and cost for 8 days (`sessions`; older ones go). The Usage card draws them
(the maintainer, 2026-10-24: "gotta visualize cloud or api usage in chart somehow", mockup B): under the week chart a thin
row of blue bars, one per hour, on the chart's own time axis, then "$ an hour, tallest $2.10" and "API credit  $12.40 this
week · $40.10 since on · Billing ↗" (`hooks/creditweek.ts`, `creditchart.ts`, `components/Credit.tsx`). On the one-row bar
a CREDIT row under USAGE: one block a day, Monday to Sunday, then the same words. With the switch off and nothing spent
this week: no bars, no lines. No cloud bars: a cloud session reports no cost back. % and $ are never on one axis.

## The feature runner waits for Bugs (2026-10-26)

The maintainer, 2026-10-26: "bugs are more important than new features btw", then "no release and new feature untill bug
queue is empty". At each pass, before docs, plan and build, the feature runner counts the item files in `bugs/` on
origin/queue (fetched fresh: `runner/ts/bugswait.mjs`, the rule in `bugswait.ts`). Any: no item starts, queue.log says
"waits: N bugs queued" once, it looks again in 5 min, and says "goes on: no bugs queued" once when none are left. A ship
that meets a bug just before its push (`runner/ts/ship.ts`) pushes and releases nothing: "<sha> not pushed: N bugs
queued", the answer `held`, the item neither shipped nor parked, its branch kept and the item built again when Bugs are
empty (an item built on top of it is kept too). The runner writes the count to `state/.queue-bugs-wait` and the Features
heading says "waits: N bugs queued" from it. The bug, tests and tools runners never look; bug fixes still release.

## VIP (2026-10-27)

The maintainer, 2026-10-27: "let it be a beautiful color [VIP] and [VIP] items ignore pause lines", "you can mark more
than one this way". It replaces Build now, which held one item per lane. `run-queue.sh vip <queue|bugs|testfix|tools>
<item name or title start>` marks an item, `unvip` takes the mark off (`runner/ts/vip.ts`). The marks are a list per lane
in `state/vip-<id>.json` (the item's file, title, who, when; mark order), with one queue.log line "VIP: <title> (by you)"
or "un-VIP: <title> (by you)" (the lane's tag first: "[bugs] "). A second mark of one item changes nothing. A mark waits for
its loop to run. A pending `build-now-<lane>.json` of the old command becomes the first mark.

The loop (`buildloop.ts`; the tools runner's `toolsloop.ts`) builds the first mark before its order, one build per lane: a
building lane takes it right after that build. A VIP item skips the automatic waits only: the usage gate and Bugs first
(its ship is not held for Bugs: env `VIP`). Everything set by hand still holds it: your Pause, your Pause here line, Stop,
and a red health check. A mark drops when its item ships, parks or leaves the queue; a build cut off by the usage limit or
the network is the same build again, so the mark stays.

On the dev board a VIP row sits at the top of its list (after the item being built), in mark order, with a violet bold
"[VIP]" before its title (one violet in both themes); the "builds pause here" line stands under the last of them. A queue row
under the pointer ends with "[ Park ] [ VIP ]", a VIP row with "[ Park ] [ un-VIP ]"; a press runs the command at once, with
no question. In flight says "then: <title> · by you" while another build runs (`devboard/hooks/vipio.ts`, `reader/vip.ts`).

## The tests runner (2026-10-22)

The maintainer, 2026-10-21: "I basically want to take the tests from the bug runner queue and put them in a separate
runner to run in parallel, and not pile up". The tests job's failing tests no longer queue as bug items in WORK.md's
Bugs: they go to the tests runner's own queue, the folder `dev/queue/tests/` (one file per item, as in the other
lanes; `queue-add --lane tests` puts one there, said as "tests place N of M"). The fourth runner
(tmux `pr-watch-testfix`, `LANE=testfix`, "the tests runner") is the bug runner's loop on that list (`runner/ts/buildloop.ts`,
the same machinery): its own folders `testfix`, `testfix-fix`, `queue-testfix`, `park-testfix` in `../pr-watch-work/`,
`STOP-testfix`, `lane-tests.json`, `PAUSED-tests`, its lines in queue.log start "[testfix] ", and an
empty queue waits ("no tests queued: waiting for one"), never stops. It has its own model and effort row, Pause and
Watch on the board ("Tests in flight" over "Tests"), its own watchdog lane and Stop (`stop-testfix`). It builds in
parallel with the feature, bug and tools runners: four builds at once, one full suite (DECISIONS.md).

Its sessions run only the failing test's file, `TEST_JOBS=4 nice -n 10 tests/run.sh <module>`, never the full suite and
never a whole other module (the full suite is the tests job's). It starts each item at once, whatever this Mac's load: one
test file is light (the maintainer, 2026-10-22: "I don't like that load is stopping the tests queue"). An item it ships goes to `dev/queue/done/tests/` (the runner moves it); one it parks goes to
`dev/queue/parked/tests/`. The tests job's items once in the Bugs moved to the tests queue at its first start (2026-10-21, done; the
mark was `state/.tests-moved`). Nothing is queued twice: `queueBugs`' dedupe reads the queue folders
and all the inboxes. Its items stay "S · bug" (the groom ranks by kind). Live at the runners' restart;
`setup.sh` makes its four folders. Tests: `runner/ts/tests/buildloop.test.mjs`, `control.test.mjs`,
`bugitems.test.mjs`, `park.test.mjs`, `queueadd.test.mjs`; `devboard/tests/testslane.test.ts`,
`reader-testfix.test.ts`.

### Recheck and batch (2026-10-24)

The maintainer, 2026-10-24: "I wonder why do we get tests one by one, why can't we do multiple before release"; picked
"Both". Before any session the tests runner runs the first items' tests on main (`runner/ts/testbatch.ts`, only those
tests): all pass, and queue.log says "passes on main <sha7>: done, no session", the item is dropped from the
queue folder (`queuedir drop`). A flaky item is never rechecked, and a run that ran
no test counts as failing. Then one session takes the first item and the S items after it, at most 5 unless the next ones
share the first one's test file; an M or bigger item is never batched. A batch is planned as one (the plan names each
item's cause) and fixed in one commit per item, in queue order, each commit's subject its item's title. Its ship
(`runner/ts/shipeach.ts`) runs each item's tests at the batch's head: a commit whose tests still fail is dropped from the
push and its item goes back to the top of the queue marked "Retry alone"; the rest push together, their tests run again
once it is gone. An item with no commit goes back the same way; a commit no item names parks the whole batch. A drop that
does not rebase, or a kept commit failing once the dropped one is gone, sends back only that fix: the others stay in the
queue and build again. A marked item is built alone next, and a second miss (no commit, tests still failing) parks it. A
page-test item is always built alone, like any failing test. A batch of one is the old flow. The recheck runs on main's head,
after the pause check, and a pass that only drops items is no build try.

## Stop and Start (2026-10-07)

The maintainer: "a [ Stop ] button, which would also be a graceful shutdown of all devboard operations and sessions,
different from pause". The dev board's Stop asks "Stop now" · "After the current items" · "Cancel" and runs
`run-queue.sh stop-all now|after` (`runner/ts/stop.ts`): `state/STOPPED`, then the end in tmux `pr-watch-stop`. Stop now:
no Claude session and no push starts; a push or release under way (the ship lock) or a tools merge
finishes; then every loop ends (the three runners, the tests job and its suite, the errors loop, the health loop, the
watchdog) and every runner session with it, not kept for a resume, and the lock on origin is let go (another Mac
may build). After the current items: each loop finishes its
item and ends by itself, then the same. The inbox items a killed build had taken are on main already (pushed before
it began); what a
build left uncommitted goes on a branch `stopped/<folder>-<time>`, its folder left clean. The board: an amber "Stopped by you at HH:MM", never red, and [ Start ]: `run-queue.sh start`,
which ends the stop (and a Pause) and starts everything; interrupted items build again from scratch. Kept: the
queues, the inbox, the logs, the branches. Never touched: your own sessions. Spec: `specs/stop-start.md`.

## The Rust runner (2026-10-29)

The maintainer, 2026-10-29: "yes to all four". The fifth runner (tmux `pr-watch-rust`, `LANE=rust`, "the Rust runner") is
the bug runner's loop on the folder `dev/queue/rust/` (`queue-add --lane rust`): its own folders `rust` and `rust-fix` in
`../pr-watch-work/`, `inbox/rust/`, `STOP-rust`, `lane-rust.json`, `PAUSED-rust`, its lines in queue.log start "[rust] ",
and an empty queue waits, never stops. Each item moves one piece of PR Watch into `prw` (`specs/rust-migration.md`).
A commit that touches `rust/` ships only when `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
`cargo test` pass on it in the fix folder (`runner/ts/cargo.ts`, cargo by `$HOME/.cargo/bin/cargo`, the log in
`sessions/cargo-<sha>.log`): one fix session, then the item is parked. `run-queue.sh start-rust` and `stop-rust` start
and stop it; `start` starts it with the others. The board shows it under its RUST heading like Tests (In flight, Queue, Done, Parked, its Pause), its NOW row and its stuck rows; the quarter-of-the-week gate comes in part 3.

The three systems (the maintainer, 2026-10-29: "all your picks"): after those checks pass, the runner pushes the commit to
the branch `ci/<sha7>` on the private github.com copy (by its URL, not origin) and waits up to 60 minutes for its run of
`.github/workflows/rust.yml`: one job each on Windows, Linux and macOS (`runner/ts/systems.ts`, `systemsworld.mjs`, the
log in `sessions/systems-<sha>.log`). A system that fails gets one fix session, then the item is parked. A system that
does not answer in time (the PC is off), or a push to the copy fails, parks the item with no fix session. The branch is deleted after. `dev/setup.sh ci`
sets up the macOS runner and the Linux runner (Docker) on this Mac.

Windows PC, once:
1. Install Git for Windows and rustup (the minimal profile, with `rustfmt` and `clippy`).
2. On the copy: Settings › Actions › Runners › New runner › Windows; download the zip and unpack it.
3. Get a token there; run `config.cmd --url https://github.com/st4s1k/pr-watch --token <token> --labels Windows --runasservice --windowslogonaccount <your Windows user> --windowslogonpassword <its password>`
   (as that user, so the service finds your cargo; the default account has none).
4. The runner then runs as a service; check it shows Idle on that page.
5. Its name is up to you; the workflow picks it by the labels `self-hosted` and `Windows`.

## The tools runner (2026-10-07)

The maintainer: "I hoped it would be automated", then a third runner, "tool runner". tmux `pr-watch-tools-runner`
(`runner/tools-runner.sh loop`, LANE=tools, run by node: `runner/ts/toolsloop.ts`; `run-queue.sh start` starts it,
`stop-tools` or `stop` ends it after its item) builds dev/queue/tools/ one item at a time. Before its commit a build runs
`run-queue.sh sonar-check` (SonarQube, below) and fixes the issues it added. The tools are the pr-watch
repo's `dev/` (2026-10-13: "I want to be able to continue development from any github host or machine, so
pr-watch-tools has to become part of the repo"), and their queue is the folder `dev/queue/tools/`, one pair per item
(`<id>.json` and `items/<id>.md`, written by code only) (the maintainer, 2026-10-21: "queue as a folder, ok"), the worktree of the branch `queue` (no shared
history with main, ignored by main; `run-queue.sh queuedir ensure` makes it, `setup.sh` and `run-queue.sh start` call it):
adding an item commits and pushes on `queue` only, so main never moves; an item lands on main and is pushed, from any
Mac. The runner writes nothing to work.md. Each pass: the clone takes main when nothing is in the way (below); the same waits as the others
(STOP-tools, Pause, the health check, the usage gate); the files added since the last look (hand-written ones are
committed first) start the groom; then the first file by the queue rule (`runner/ts/queuedir.ts`, the board's
`reader/order.ts`: pinned first, the 3-day jump, then S S S M M L from the lane's turn), or a file it cannot read said in
queue.log (never "empty"; 2026-10-08: six items written as bullets waited six hours): a fresh worktree of the repo at main,
`../pr-watch-work/tools`, on branch `tools/<slug>` (the board's types copied in), one build session in its `dev/`
(`runner/prompt-tools.md`, the tools lane's settings) that commits ONE commit and ends `READY` or `PARKED`; then the
runner's own check (`devboard/check.sh --no-update`, a clean worktree, rebased on a main that moved; a rebase whose only
clash is the board's "version" line takes main's version and bumps it as the item bumped its own, minor or patch,
`runner/ts/versionclash.ts`; after a passed check, a main that gained only work.md, specs/, notes/, mockups/, memory/,
runner/charter.md or pr-watch's own files outside `dev/` gets no new check), one fix session when it fails; then under
the land lock the item's commit pushed to main under the ship lock every runner pushes with (a main that moved
meanwhile: rebased, checked again unless only words; GitHub not reachable: the push waits, as the others'), then its file moves to
`dev/queue/done/tools/` with "Done: <sha>" (one `queue` commit, "done: <title> (<sha>)"); an item built in parts keeps its
file with the new words the build wrote to `state/items/tools-<slug>.item` ("part: <title>"). Parked: its file moves to
`dev/queue/parked/tools/` with "Parked: <time> · <why>; its branch: <branch>" ("parked: <title>"), main
untouched; `run-queue.sh unpark tools <title>` (the board's Unpark) puts it back ("unparked: <title>"). An item with
no file is only said in queue.log. A queue save that fails is said in
queue.log, never a stop; the item is picked again. The build session reads its item's text from the file
(`<tools>/queue/tools/<id>.json`, named in its RUNNER NOTE) and never edits `dev/queue/`. The worktree and branch
gone. A change only under `dev/` makes no release: the tools runner never cuts one, and the feature and bug runners
replay their items over it.
Then the clone (the live folder the runners run from) takes main by a fast-forward, never over its own commits
or edits: while it cannot, the item stays Live, why in its note ("waits: your edits to dev/x in the clone"), and each
pass tries again. Edits under `dev/memory/` and `dev/notes/` it commits itself first (one commit, "Memory and
notes, from the clone", only those folders, pushed under the ship lock, not while a runner cuts a release); a file main
changed meanwhile is left as it was and is the wait's reason. Any wait is written to `state/live-wait.json` (why, how
many commits behind, since when), shown amber on the board's NOW card ("Clone waits: <why> · N behind · since
14:23") and told once to the pr-watch-dev session; the file goes once the clone has main. Still failing, a clash with main or a session that asks: its file moves to `dev/queue/parked/tools/`, its
branch kept. Runner files the clone took (run-queue.sh, runner/, board/, usage/,
hooks/, and the board's reader and statefiles.ts, which the runner's TypeScript reads with), also ones that came from
another Mac: `run-queue.sh restart` (each runner that runs stops after its item and starts again on the new files, one
you stopped stays stopped; restart-wait runs in its own tmux session, so the tools runner never waits on itself); the
board reloads by itself. Each stage in `state/tools-flight.json`, each step in queue.log ("[tools] "). The watchdog
starts a tools runner that ended with no word of its own again, and gives one that stopped with a reason a doctor (at
most 3 in 12 h). Spec: `specs/tools-runner.md`.
Built in the cloud (2026-10-16, the maintainer: "yes" to building in the cloud until the included cloud credit ends;
`specs/cloud-builds.md`): with a runner's source on cloud and the cloud master switch on (the SETTINGS card's radio and the switch at its foot,
`run-queue.sh source tools cloud`, `run-queue.sh cloud on`; `run-queue.sh settings tools --cloud` says on),
`claude --cloud` builds the item on a branch `cloud/<slug>` (`runner/prompt-cloud.md`), the runner waits for it on
origin (at most 3 h), takes it into `tools/<slug>` and goes on as for a local READY: its own check, the fix session, the
landing or the park; the cloud branch is deleted after. No session, or no branch in time: built here, why in queue.log.
`runner/ts/cloud.ts`, `cloudworld.mjs`; the board's In flight links the session's page. The app's queue and bug runners
have the same radio each (`run-queue.sh settings "" --cloud`, `bugs --cloud`; off by default: the pick starts on the API credit): the cloud builds on
`cloud/<slug>` from main (`runner/prompt-cloud-app.md`), the branch is moved onto the item before it and shipped as a
READY (`runner/ts/appcloud.ts`); the usage gate does not hold a cloud build, in either loop.

## Adding to the queue while the runner works (2026-10-01)
- An item in `dev/queue` is `<lane>/<id>.json` plus `items/<id>.md`, written by code only (`queue-add`, `queuedir`). `queuedir sync`
  turns any old `<name>.item` file into a pair once, in one commit on `queue` (a fault: nothing is committed, one "not queued:"
  line in queue.log for Errors), and refuses an orphan (a JSON with no `.md`, an `.md` no JSON names) with a line, never silently.
  A move of an old `.item` is refused until then ("not a pair yet").
- Write the spec in `specs/<name>.md` and the item in `inbox/<pos>-<name>.item` (its bold title, `*(size · kind)*`,
  the maintainer's words, `Spec: ...`; lines after the first need no indent). The runner takes it into the queue
  folder at its next pass (`inbox-take`); no stop needed. Its place is the rule's, not <pos>: turns over size,
  S S S M M L, from the list's turn in `state/queue-turns.json`.
- A new item has the personal and company strings of `tests/strings.sh` put out of it (`runner/ts/stringscrub.ts`,
  shared with `queue-add`): a home path as ~, a team repo as "team-repo"; the commit hook would refuse the whole
  queue change for one.
- Each pass takes the inbox into the queue folder with `run-queue.sh inbox-take <app|bugs|tests>` (`runner/ts/tools/inbox-take.mjs`;
  2026-10-07: an item failed while the removal beside it went through, and the queue lost an item): an `.item` file
  becomes a pair with its `Queued:` line, and a file used moves to `inbox/done/`.
  The counts go in queue.log; a count that differs removes what was written and nothing moves. It prints "took N", or
  "nothing to take".
- Grooming by itself (2026-10-07, the maintainer: "you can even groom the queue"): `devboard/hooks/reader/order.ts` is the one order
  of a list (`queue-add` places with it, the runners read it): items whose line says "Pinned: first" on top, another Pinned item
  where it is, one with a line "Placed: last" (or "Pinned: last") at the bottom, its 3 days still counting, then the rule: turns
  over size, S S S M M L, from the list's turn in `state/queue-turns.json` (a size with no item passes its turn on;
  within a size bug > behaviour > feature > docs > polish, then the oldest, move-outs last), and an item whose
  `Queued:` line (`inbox-take` and `queue-add` write it) is over 3 days old goes right after the pinned ones. The board, `/progress`, and all four runners read the same order from the item files of `dev/queue/<lane>/` (migrated across `tools`, `app`, `bugs`, and `tests`): `devboard/hooks/reader/order.ts`, the same order. A runner that starts an item moves its list's turn on (`groom turn`). Each runner syncs `dev/queue/` at the start of its pass and takes the first item file by that order, without a queue commit on `main`.
  `queue-add` places a new item by the same order. Each time a pass adds an item (the maintainer, 2026-10-19: "groom the queues every time a new item is
  added, build and bugs go together, tools are another thing, groom it only when a tool item is added to the queue"),
  one short `groom` session starts, once the change is on main. Two scopes: the Queue and the Bugs
  (the feature and bug runners share one session at a time) and the tools' queue (the tools runner's own).
  A pass that adds several items starts one session; an add made while one runs starts one more after it, never two
  at once. What was added waits in `state/.groom-wanted` (the tools': `.groom-wanted-tools`) until a session takes it;
  the session's lock is `state/.groom.lock` (`.groom-tools.lock`; its pid, a dead holder's, or one held over 2 hours, is taken over), and a
  held lock keeps the wants for the holder or the next pass, and so does a session cut by the usage limit or the network. A removal or a reorder adds nothing, and a groom's own
  drops start no groom. The session reads the new items first and checks every item against DECISIONS.md and the
  newest decisions (the tools': README.md and specs/), and each new item against the others. It drops only what it
  proves shipped or duplicated (`groom drop`: the item's file to `later/<lane>/` on the `queue`
  branch when it has a Valuable line, else deleted, git keeping it; a fold ("folded into …") leaves outright), and
  asks you about the rest, a decision against it, two items to merge, or an item whose code a queued spec's later step
  rewrites anyway, never dropped (`groom ask`). It also carries out three rules itself (2026-10-20, the
  maintainer: "make sure what we did now with the queue becomes part of the grooming session"), with `groom drop`
  and `queue-add <name> <file> --force` (the tools': `--lane tools`, each part dropped with `groom drop tools`), the merged item keeping every part's facts and
  every maintainer line (Pinned and Placed too), the only place it changes an item's words: two or more S · docs items fold into one docs
  item; two or more small refactor items ("Move-out:", S or M) fold into an open wave of at most 6 parts, or a new
  wave (L and XL stay alone); a pin that puts a refactor ahead of an unpinned fix, bug or visible item is moved, the
  chain's head pinned right after the last such item. `state/groom.json`, on
  the dev board's Waiting on the side ("Groom") and in /progress, each ask only while its item is still in a list
  (dropped by hand: gone; the next groom of that scope starts its part of the record afresh). queue.log says what
  started it ("groom: 2 added to Bugs"); `state/.groomed` is only the last groom's time. By hand:
  `run-queue.sh groom <queues|tools>` runs what is wanted.
- The docs sweep (2026-10-13, the maintainer: "dont forget a docs sweep periodically to keep everything up to date,
  images docs etc"): once a day by itself (24 h after the last, `state/.docswept`), the feature runner starts
  one short `docsweep` session. It reads what shipped since the last sweep (the releases after the one the last sweep
  saw: CHANGELOG.md, git log) and checks the pages those touch against the code on main: README, docs/, the tour's
  stops, the skills' step gists and How it works, the ticket board's README, and four dev pages (`DEV_PAGES` in
  `docsitem.ts`: `dev/README.md`, `specs/devboard.md`, `specs/model-effort-tree.md`, `runner/charter.md`; the
  maintainer, 2026-10-27: "A named list"); every other page under `dev/` stays out. Once
  a week (`state/.docswept-all`) it reads every page. No release since the last sweep: no session; a session that
  did not end READY: the next one starts from the same release. The session
  changes nothing: it notes each drift (`run-queue.sh docsweep drift <page> <old> <new> <vX.Y.Z>`) and each picture
  of an old look (`docsweep picture`); after it, `docsweep queue` makes one docs item ("Docs sweep: <pages>."
  S · docs, M over 4 pages), a bullet per page with its drifts ("It still says <old>; it is <new> since vX.Y.Z") and
  every picture of that page listed for re-shooting at its size with the README-pictures tooling, never by hand.
  When a sweep item still waits (the Queue or the inbox), the new pages fold into it: the
  waiting one dropped (its inbox file deleted when not applied yet) and one new item holding both, through `queue-add`; a
  dev page's item goes to the tools lane, its own ("Docs sweep: <pages>."); a page a waiting sweep item names (the Queue, the inbox, Waiting for the
  maintainer) is left. One queue.log line ("docs sweep: 2
  queued: README.md, …", "nothing drifted"), `state/docsweep.json`, and the dev board's Waiting on the side ("Docs
  2 queued · last 07:10").
- `run-queue.sh start [sha]`: with a sha, that built commit is tested and shipped while the next item builds on it.
  It also starts the watchdog (tmux `pr-watch-watchdog`); `run-queue.sh unwatch` ends it (do that before working on
  a stopped runner by hand).
- Flaky tests (2026-10-04, DECISIONS "A flaky test is a bug"): a test that fails in the full run and passes alone
  (in the rerun, or 3 of 3 alone after a fix session) goes into `state/flaky.log` and becomes an S · bug queue item at once
  (`runner/ts/suite.ts` and `runner/ts/bugitems.ts`, through `queue-add`: "<test> passes every time."); a test
  flaky before gets "rewrite it or delete it". The board's Waiting card counts only the last 7 days of flaky.log, each
  test once (2026-10-13; `devboard/hooks/reader/flaky.ts`); the file keeps every line. The rerun after a failed full run takes only the failed tests by name (their class when a setUpClass
  broke or a part hung); full runs and quick checks at TEST_JOBS=4.
- Settles by itself (2026-10-04, the maintainer: "I want to be sure that work is done, and problems are resolved ...
  when I clear the session and go to sleep"): a suite still red after its fix session ships when each failing test
  passes 3 of 3 alone (`state/flaky.log`), else the item is parked (`runner/ts/park.ts`: its file out of the queue into `dev/queue/parked/<lane>/`,
  its build at `refs/parked/<slug>`, the queue goes on; two parked
  in a row stop it). A park finds the item by the title its build started with (the "start:" line; a build may rename
  it), else by the build's subject; an item neither finds is said in `queue.log` and the park fails. A session stopped by the account's usage limit
  is tried again a minute after the limit resets, never parked: the time its message names ("resets 8:50pm
  (Europe/Athens)": "again at 20:51 (the limit resets 20:50)"), or 30 min when it names none or one more than 5 h
  away (`runner/ts/limitwait.ts`; every runner and the ship's fix session; the watchdog's doctor at most 30 min
  later, so the watchdog keeps looking). /progress names parked items and flaky tests.
- The watchdog fixes whatever goes wrong, in every lane (2026-10-08, the maintainer: "fixing is your responsibility,
  or rather orchestrators responisiblity, the main runner"; spec: `specs/watchdog.md`). The runner, the bug runner,
  the tools runner, the tests job, the errors loop and the health loop each get one doctor session (at most 3 in 12 h
  a lane, no usage gate) for: a stop that is not STOP nor an empty queue (then the runner starts again); a release
  that failed (fixed, then cut again: `run-queue.sh release`); a stage or session stuck, past three times its usual
  time awake from the last ships and builds, at least 10 min, with no new line from its lane nor a new step from its
  Claude session; the Mac's sleep does not count, dark wake with the lid closed neither (noted at each look in
  `state/.mac-sleep` and `state/.mac-dark`). The doctor ends the hung process; still stuck, the lane restarts, a ship
  that hung shipped first. A lane gone with no word starts again (the tests job too when it was never seen running); one
  turned off by `stop-tests`, `stop-errors` or `unwatch` stays off until `start`. The doctor settles it (rebase, fix,
  ship through `run-queue.sh push`, park, end a process) and fixes the cause where it lies: PR Watch's scripts as an
  S · bug item, the tools as a tools item in `dev/queue/tools/`. Every runner session's prompt opens with `runner/charter.md`,
  who does what. Each step in queue.log: "watchdog: <lane> <what went wrong>: <what the doctor did>". The watchdog
  starts again by itself when its code changes, and `run-queue.sh restart` restarts it at once. The dev board reads
  the ship that runs (a Check with no line yet shows as running), shows a stuck stage amber ("stuck 3 h 52 min
  (usually under 1 min) · the watchdog is on it"), then "Unstuck at 02:31 (Check ran 4 h)" for an hour; red stays
  for a runner that stopped.
- The flow watch (2026-10-21, the maintainer: "a monitoring of some sort, to catch bugs in flow in time"; spec: "The
  flow look" in `specs/watchdog.md`): every 10 min the watchdog reads PR Watch's move log (`state-machine.log`) and its
  tables (`pr-watch-ctl.sh states --json`) and tells the dev session `pr-watch-dev` one line per new signal, once:
  a move with no row ("would refuse", "refused"), a key past its state's time limit, an expected next step that did
  not come in its time, and a kept PR or ticket step that GitHub or Jira contradicts (truth, from the app's own
  files, told on the second look; the watch queues that one as a bug itself, no triage; a false one is a change to
  the truth column in `bin/tickets/prstates.py` or `states.py`). The open signals are in `state/flow.json` (said or
  not; a signal closes when its key moves on). A session that cannot be reached leaves them unsaid for the next
  look. No AI runs for a quiet look; the send is one Haiku run. Nothing on the dev board. Until PR Watch prints the
  tables only the first signal comes, and the day's first line says why. The dev session triages the other signals:
  a real bug goes to the bugs lane (`run-queue.sh queue-add`), the ticket through its own session; a false signal is
  an app item on the tables' limits or expects.
- Paused (2026-10-06, the maintainer: "if connection disappears assume it's paused", "resumed automatically if
  healthcheck is green", "operations that don't require claude let them finish"): `run-queue.sh health-check` (`runner/ts/healthcheck.ts`) checks GitHub,
  Claude's servers and Claude's login (`state/health.json`, every 30 s from tmux `pr-watch-health`); while it is red,
  or while `state/PAUSED` exists (the dev board's Pause, `run-queue.sh pause`; `resume` ends it), no Claude session starts; a
  session the network or a Pause cut off goes on in the same session (`claude --resume`, its id from `runner/ts/tools/live.mjs`)
  once it is green. So does one that ended while its background task still ran: `claude -p` stops that task 10 min
  after the last turn ("Background tasks still running" in its .err), and the session is told to run it again in the
  foreground (found 2026-10-09: a build's review agent stopped so, no READY line, the runner stopped). Suites, parse
  checks and git steps go on; Pause lets a running suite finish and starts no new one.
- Login failed (2026-10-22, the maintainer: "yes"; the account lost Claude Code access for 26 min, the health check stayed
  green and every runner stopped): a session that ends on the login's words ("disabled Claude subscription access", "Please
  run /login", "Invalid API key", "OAuth token", "Not logged in", "Failed to authenticate"; `runner/ts/session.ts`) is a wait,
  never a failure: its item is set aside and built again, no try counted, no Opus retry, no park, no stop. The first such end
  writes `state/login-failed` ("<time>"); while it is there no Claude session starts, as for a red health check
  (`runner/ts/waits.ts`). A probe, `claude -p "Say ok"` on haiku, low effort, no tools, at most every 5 min
  (`runner/ts/login.ts`, `loginworld.mjs`), finds when it works: the file goes and queue.log says "login failed at 17:32,
  waiting; started again at 17:58". The API credit gone has its own wait, with no probe.
- Each runner pauses on its own (2026-10-09, the maintainer: "I wish I could choose which runners to leave going
  overnight", "pause not stop"): an In flight card's Pause (`run-queue.sh pause queue|bugs|tools`, `resume <runner>`)
  writes `state/PAUSED-<runner>`; only that runner's Claude session ends (its pid's `.how` names its runner), it starts
  no new session or item, and at Resume its session goes on in the same session. The others go on; a push or release
  under way finishes first, a rebase session in it too (it holds the ship lock the other runner pushes with). The RUNNERS card's Resume leaves a runner paused on its own as it is; Start clears every
  Pause. The watchdog sends no doctor to a runner paused by you, nor do the tests job, the errors loop and the
  watchdog's doctors wait for a runner's own Pause.
- The tests job pauses on its own too (2026-10-15, the maintainer: "I want to be able to pause the test job, full suite
  on each release, I assume it may load the mac"): the Tests heading's Pause (`run-queue.sh pause tests`, `resume
  tests`) writes `state/PAUSED-tests`; the suite running now ends (its tmux session started again), no suite starts
  until Resume, and at Resume it tests the newest release (the ones in between are covered by it). The heading says
  "job paused". The watchdog leaves it alone while it is paused.
- Pushes wait for GitHub (VPN off, outage) instead of stopping; a release commit on main is replayed over
  (CHANGELOG.md merged by `run-queue.sh changelog-merge`, tests/architecture.json by `ratchet-merge`:
  `runner/ts/mergedrivers.ts`), and again each time main moves while the push waits. Only a
  replay that cannot stops the runner: "stopping: the push could not land".
- Helper: `run-queue.sh unpark <app|bugs|tests|tools> <title> [item file]` (a parked item back in its queue:
  `runner/ts/tools/unpark.mjs`).
- `usage/usage.ts` (`run-queue.sh usage`): live numbers from Anthropic (cached 5 min), else estimated forward from the last reading
  (`usage/usage-anchor.json`), else from the calibration; `--series` the week hour by hour for the board's chart,
  with when the week started (the Day view's hours). Anthropic's week is a whole %: each reading keeps when it last
  went up, and the gate, `--series` and the pace words add the tenths this Mac used since (`usage/tenths.ts`, at
  most x.9, also after a failed fetch); the % shown stays whole, the tenths said after it for the board's forecast.
