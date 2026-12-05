# Dev board: a window that shows everything the development flow runs

The maintainer (2026-10-04): "now we need a dashboard for the development flow =) add it to the queue, I want to see
all the watchers, agents, everything running". Then, on Claude Code's mods: "it might be worth looking into claude
mods newly introduced, to avoid building a separate app", and "yes on devboard mod".

Tools-side, not pr-watch: it names this Mac's paths and is never shipped. The window is the Rust crate `dev/board-window/`; `dev/devboard/` holds only the dev tools' version line (`.claude-plugin/plugin.json`). The Tools runner builds its items.
Build after the weekly usage reset (Mon 08:00), not on the last points of a week.


## What it is

A window of its own, drawn with egui: the Rust program in `board-window/` (DECISIONS "The dev board is a window of
its own, drawn with egui, not a Claude Code plugin", 2026-10-29). `/devboard` (`prw-dev open`), the PR Watch (Devboard) app (`prw-dev app`, `src/bundle.rs`), or `prw-dev run prw-dev` opens it. Its Dock icon is `board-window/assets/devboard-app-icon.png` (`devboard-icon.png` in `src/window.rs`; the maintainer, 2026-10-30, variant B). The terminal board it replaces
ran inside the Claude session (17 to 90 % CPU and about 1 GB with it open) and drew its charts as pictures Claude Code
placed and deleted itself (the leftover chart lines). The layout and every look are in `~/.pr-watch-dev/mockups/board-window/`
(pictures and `ux-check.md`); how it opens, reads and acts is below ("The window").

- **The plugin keeps no command** (the maintainer, 2026-10-29, quiz "Only /devboard"; the command went with the app,
  2026-11-01). No pane, no read loop, no toasts, no line under the prompt. `/progress` is the progress skill, which runs `prw-dev run progress`.
- **One reader** (`board-window/src/reader/`, Rust): it reads the runners' files and processes and gives every number the
  board shows, typed. The window reads with it in its own process, no node (`live.rs`); `/progress` is the same read as lines,
  `prw-dev progress <tools> [flags]` (`src/progress/`, run by `prw-dev run progress`);
  with `--json` it prints the names the runner's health check and error watch read (`Progress::json` in `progress/mod.rs`; both take
  them in their own process, `Progress::data`); the usage gate takes the typed read itself (`Progress::read`). The window computes Sessions (yours, the others on this Mac, Clean up), the Log, each runner's
  state, every lane's Queue and In flight (the Tools lane's too), the tests job and a release's suite log, and all of
  `usage.chart` itself (the gate's room, where builds stop, each day, the week from now (`zig`) and the picked mode's limits (`limits.rs`); `board-window/src/chart.rs`). On the Week chart each limit line has a tag on the Y axis at its height now: the number only, in the line's colour, no box; the legend has a ring row, "Builds go on".
  Every mode draws the week's line (`week_line`). It runs from the week used now to 100 % at the reset, as the dev chat's room line does (`cmds/usage/chatroom.rs`). A tag gives its room until the next day start. The legend calls it "Week's line". In `workdays` the red line is the measured reserve, drawn from now to the week's end with no day steps. Own use is the week's use less the builds' use. Its daily rate times the days left is kept. Builds stop at 100 % less that.
- **Every button runs a `prw-dev run` command and never edits a file.** The list is below ("The window").

## Rules

- Reads only; the actions are `prw-dev run` commands: Pause and Resume (every runner, or one on its own card), Stop
  (asks how) and Start, Park and a row's priority, Unpark, Queue it, Mark all seen, Clear done, End and Clean up, the settings and
  the gate's mode. No secrets on the page (no tokens, no account e-mail).
- A control has one look per kind (`~/.pr-watch-dev/mockups/board-window/ux-check.md`). A file of the window's Rust holds one type with
  its impls; over about 800 lines the type splits (DECISIONS "The code is types with methods"). The devboard plugin has no TypeScript left; only the settle mod has.
- Tests: `prw-dev run check` runs them all. The settle mod's tests, the type check, the plugin check (`claude plugin validate` on the settle mod), the Python left, and the
  window's (`cargo nextest run` then `cargo test --doc` in `board-window/`, a failed test rerun once alone: each button gives its command to a recorder, a stand-in script at the program's place
  gives reads, egui_kittest presses hover, fold, sort and resize). Nothing real runs in a test.
- Its words follow `specs/writing-std.md` (the maintainer, 2026-10-07: "you can apply those standards to the mods as
  well and skills, their outputs or displays"). A control says what it does, one word for one thing, an error says what
  to do next. The queue.log lines it shows stay as the runner writes them, because its readers read them word for word.
- Done when the maintainer can answer "what is running now, and is anything stuck" from the window alone.

## The window (2026-10-29)

- **Width:** the cards stop growing at 1,100 pt and stand in the middle of a wider window (the maintainer, 2026-11-04: "can the content be less wide in full screen?", "ok" to 1,100; it was 1,400) (`WIDEST` in `lib.rs`).
- **Open it:** `/devboard` (`skills/devboard/SKILL.md`, `prw-dev open`), the PR Watch (Devboard) app in `/Applications` (`prw-dev app` also writes `state/Devboard.dmg`), or `prw-dev run prw-dev`: the window's pid is in
  `state/prw-dev.pid`. At start it adds `/opt/homebrew/bin`, `/usr/local/bin` and `~/.local/bin` to `PATH` (`dockpath.rs`), so a Dock start finds `tmux`. One window (the maintainer, 2026-10-31, quiz: "Bring it to the front"): the window holds
  `state/prw-dev.lock` while it runs (`once.rs`; the OS drops the lock when the process ends, so a stale one blocks
  nothing). A second start opens nothing, brings the open window to the front (it writes
  `state/prw-dev.front`, which the open one watches) and says "The devboard is already open: brought it to the
  front." Restart to update's new window waits 30 s for the old one's lock, then stops the old pid (`state/prw-dev.pid`) and takes the lock. The program missing, cargo builds it first
  (`prw-dev run setup board` builds it too). It runs apart from the session; its words go to `state/prw-dev.log`.
- **The Mac's load** (the maintainer, 2026-10-30: "I wanna see mac load here", "B, cells up to 20"): in the header, left
  of Live, "Load 12.0 · 10 cores" and 10 cells that fill up to the runners' limit (twice the cores, or `testfix.load` of
  the config). Grey up to the cores, amber above, red above the limit. Read from the system at most every 5 s while the
  header is drawn; it never asks for a frame (`loadmeter.rs`, `tests/loadmeter.rs`). The cores go by the header's fit
  (below). A click on it opens a panel and a second click closes it (the maintainer, 2026-11-24: "I wanna see memory usage
  and cpu usage when I click on the load in devboard", "and other relevant info"). It holds the 1, 5 and 15 minute load,
  the cores and the runners' limit; the CPU in use and the top 8 programs by CPU; RAM used and free, pressure, swap and the
  top 8 programs by memory, each program once with a count; what we run (cargo and rustc by work folder, claude, agy,
  prw-dev) with count, CPU and memory; the main disk and the builds disk; and fseventsd's memory, amber over 2 GB. One
  `ps` read plus `vm_stat`, `sysctl` and `df` on a thread every 2 s while it is open, none while it is closed, and
  "Reading…" until the first answer (`loadpanel.rs`, `loadreading.rs`, `procs.rs`, `tests/loadpanel.rs`,
  `tests/procs.rs`, `tests/loadreading.rs`).
- **Status** (the maintainer, 2026-10-30: "this could be in the top thingy where Live is", then "maybe a more general name
  like Status, that opens a (something) when you click it, instead of Nothing stuck"): in the header, left of the load, one
  small flat button: a green check and "Status" when all is fine, an amber mark and "Status N" when N things want a look, a red
  mark when something is broken. Before the first read it is a plain "Status". A click opens a popup, one row per check with
  its state in words and colour: Stuck (the reader's rows, `reader/stuck.rs`), Watchdog (On with the doctors used in 12 h, or
  red "Off: nothing finds stuck items" while a runner runs, plain under your Stop, when you switched it off (`holds.off`) and when no runner runs; its hover says what the watchdog is), Builds (which Mac holds the
  build lock, `reader/originlock.rs`: "Here", "On <host> since <time>" and "No lock held" plain and not counted, "No network"
  amber and counted) and Read (the lines of `unread`, the reads that came out wrong, and the last read's time, "read 220 ms"). A click outside closes it. The Watchdog
  row left the Runners card, and the red "N not read" is gone: Status's Read row counts it. A narrow window drops, by measured
  room (not by fixed widths), "follows changes", then the subtitle, then the load's "· N cores", then the time (`header.rs`
  `fit`, `status.rs`, `tests/status.rs`, `tests/builds.rs`). The load reads "Load 3.2 · 10 cores" and its cells left to right.
- **Done N** (the maintainer, 2026-11-13: top bar button, 13 pt green, since Mark all seen, read only): in the header, between
  Status and the week. N is the five lanes' done added up (`LaneHead::done_total`); "Done" is dim, N green above 0, grey at 0,
  a red "?" when a lane's Done is not read. A click opens a read-only popup, one striped row per lane: "App features  2 done  since
  09:30" (a mark of today shows its time, another day its day and time, none "never marked"). It drops after the time and the
  subtitle (`donebutton.rs`, `tests/donebutton.rs`).
- **A costly build** (the maintainer, 2026-10-31, "Build as drawn"): Notifications says once per build, amber, when a
  build's own cost is twice its usual: "Tools: <item> has cost 9.0 M, twice a usual build (3.0 M)" (`notes.rs`,
  `tests/costly.rs`). A dismissal is by the lane and the item's part, so a cost that moves on does not bring it back.
- **Restart to update** (the maintainer, 2026-10-30: "can we have a button on it appear saying to restart or update or
  whatever"): when the clone's main has a newer commit that touches the program (`src/`, `assets/`, `fixtures/`,
  `Cargo.toml`, `Cargo.lock`; `build.rs` stamps the built one; command-only files (hooks, guard, topics, away, groom-check) build quietly: no restart, no Devboard updated note; the note joins commits with one title into one line, "(parts 2 to 4 of 5)" or "×2"; a release note shows under 15 min with its titles), checked after each `git fetch` (a build whose commit was rebased off main counts as older), the window restarts itself, once per window, unless a popup is open or Auto-update is off (`restart::due`). The Update item is always beside
  Live and opens a popup. It holds the status, an Auto-update box and an Update button at the right. The box is ticked by default and saved as `autoUpdate` in `state/sessions.json`. The button works after a failed build or with the box unticked. It runs `prw-dev restart <x,y,w,h>`: cargo builds, a good build opens the new window at this one's size and
  place and the old one closes; a failed build is a line in Notifications and the old window stays. While it builds the
  button says "Building…". The old window removes the pid file only while it holds its own pid. The new window
  waits for the old one's lock (`state/prw-dev.lock`), stops the old pid if it stays past 30 s, then opens.
- **It reads** itself, in Rust, on a thread (`live.rs`), with no node: at the start, when a file changes in `state/`,
  `queue/` or `sessions/` (the `notify` crate) once it has been quiet for 60 ms, never twice within 250 ms
  (`MIN_GAP`) nor within twice what a read took, and every 30 s for the clock. A changed file shows within 0.5 s
  (`tests/live.rs`). The files a running session writes at every step (`live.log`, `<answer>.live`, `suite-<sha7>.log`)
  wake no read: a build would keep the window reading all the while. Done matches titles through one map per read. Git's answers are
  kept: tags until a ref of main moves, a commit's subject and CHANGELOG by its sha, so a read with no ref moved starts no
  git for them. A read that breaks
  (a panic is a failed read) keeps the last board; the header says "Read failed". Folds, sorts, the open row and the
  picks stay across reads. `git fetch` (every 5 min), `prw-dev run usage --figures` (every minute, or when `gate.json` changes; no node start a minute; its series is
  `prw-dev run usage --series`) run on threads of their own (`slow.rs`); the
  usage figures (JSON) and the week's series are kept in `state/.progress-usage` and `.progress-series`, the read takes them, and each run asks for a read. A read never
  waits on them or on a button (`tests/slow.rs`: stand-ins that sleep 10 s). `/progress` runs its own fetch and usage
  figures each time (`progress/mod.rs`, in its own process), keeps the look in `state/.progress-seen` (`--peek` leaves it) and says a fetch that
  failed on stderr. Every clock, process-table, tmux and path read of the reader takes one `Moment` (`reader/moment.rs`),
  so a test reads a saved state folder at a made-up time (`PRW_NOW`, `PRW_PS`, `PRW_PANES`): `tests/progress/{day,room,parked}/`
  hold three of them with the lines node printed on them.
  The window makes some fields itself, in Rust, from files kept in memory and read again only when they change
  (`reader/`). Part 3 is done: the pauses, the Stop, the watchdog and Settings come typed, each under one key
  of the read (`holds`, `watchdog`, `settings`: `reader/holds.rs`, `watchdog.rs`, `settings.rs` with `models.rs`),
  and the cards use the types, no field is looked up by name. A value the reader does not know (a model, an
  effort, a source, a time, a ps that could not run) is an error: it is drawn red where it belongs, with the file and the
  value, and the header counts it. It is never a default; a missing value is the runner's own default, not red.
  `reader/log.rs` reads queue.log with its archive days. Part 2 is done. `reader/procs.rs` reads ps (a ps that cannot run is an error, not an empty table) and tells the processes under a runner, under the tests job, the session labels and a running ship; `reader/ship.rs` reads queue.log for what builds, pushes and releases take and the item built and not pushed yet. `reader/runners.rs` takes a release being cut, a test rerun and a planned restart from the table. `reader/watchdog.rs` makes the Watchdog (running when `prw-dev run watch` is in the table, red when ps could not say, its last line from queue.log); `reader/doctors.rs` the doctors each lane used in 12 h, from the lanes' files. Part 4 is done: Sessions and the Log come typed (`sessions`, `log`). `reader/sessions.rs` makes the runners' sessions (label, pid, minutes, lane, what each cost so far, where it runs and on which model) and `reader/claudes.rs` yours and the others on this Mac, from Claude Code's own session records (a record counts while a claude process runs by that pid, started no later than the record plus a minute), and Clean up (yours, idle, not named by hand, not pr-watch-dev nor a chat that took a topic's name, `~/.pr-watch-dev/topics/<name>.md`). `reader/transcripts.rs` reads the cost from Claude's logs, each reply once, from where the last read stopped; the places are kept in `state/.progress-board-costs.json`. `reader/log.rs` also makes the Log's last 30 stamped lines, newest first. A cost, a source or a model the reader cannot tell, a record that is not JSON, a queue.log that is gone and a ps that cannot run are errors, drawn red and counted in the header; a cost is never 0. Part 5 is done: `runners` has the five runners' state, typed and the same for all five (`reader/runner.rs`: restarting, stopped, off, stopping, paused, building, shipping, running, waiting), made from the runner's loop under its tmux session, its own lines in queue.log (`reader/lanes.rs`; the tests job's lines are told apart in `reader/jobs.rs`), the hold files (`holds.stops` is each runner's stop after its item), what it builds (`reader/building.rs`: the item of its last "start:" line, its build or plan session, how long, what it cost so far) and what it ships (`reader/shipping.rs`: its check, push and release, each waiting, running, done or failed; git gives the title, the release tag that holds the pushed commit and a build that changed only WORK.md). A runner at the ship lock is Running, a planned restart or a stop file reads Restarting or Stopping, a runner whose queue ran out or that you stopped is no fault (`calm`), the whole week of the gate pauses the feature runner not at all. The Runners band reads the typed pause. A ps, git or log read that fails is that runner's error, in red, never "Not running". Part 6 is done: `queues` has every lane's Queue rows (`reader/queue.rs`, and its parts: `partsrow::queued`) from the item files in the order the runner picks them (`reader/order.rs`: S docs items, over 72 h old, then the turns S S S M M L from `state/queue-turns.json`), the item being built first, then the highest priority first, what each waits for, its spec when the file is there, and what each is expected to cost and take (`reader/buildcosts.rs`: the middle of the last 10 finished builds of its size and kind, else its size, else all; the runner's usual build for the minutes). Since 2026-12-01 the cost comes from whole items: `reader/itemcosts.rs` (`table` and `history`) keeps one row per item in `state/item-costs.json` (its estimate at its first session, its real cost when it shipped) and the estimate is the middle of the last 10 shipped of its size and kind, else its size, else all, else the builds. Finished builds are read once from `sessions/*-build.txt` and kept in `state/.board-build-costs.json`. A row with no estimate says "No build to go by yet." (never "about 0 min"); an item file the read cannot use is a red line under the rows, counted in the header; an XL is a size. Part 7, 8 and 9 are done. `flights` has each lane's In flight, typed (`reader/flight.rs`; the Tools lane's in `reader/tools.rs`): the item furthest along as stages (`reader/stages.rs`: Plan, Build, Check, Push and Release, or Plan, Build, Check, Merge and Live; no Plan for size S), each waiting, running, done, failed or held, with its number, its words and its weight; its title with its part (`reader/parts.rs`, from the item's own text and the pushed commit's subject), its size and kind from its item file, what its build cost on its own (`units`: its session's cost so far, or the finished build of its lane found by its commit, else its title; none is "not known yet", never 0) and what a build like it usually costs (`usual`). `reader/shipped.rs` makes an item handed to its check (the Build's times from `reader/buildspan.rs`, the Check on its step, a rerun of failed tests or the item's own suite found by `procs::suites_in`, the Push with the time of its line, the Release being cut or the next version from the newest tag and the commit's CHANGELOG); `reader/hang.rs` and `reader/flight.rs` say when a stage is stuck: past 3 times its usual time, at least 10 min, with no line from its lane and no step in its session's `<answer>.live`, the Mac's sleep (`state/.mac-sleep`) not counted, and what the watchdog does about it. A failed stage is a red cross with its words ("does not parse: b.sh c.sh · a fix session works on it"), a held one a grey pause; a state the window has no word for, or a git call that fails, is that lane's red line, counted in the header. The Tools lane's four stages come from `state/tools-flight.json` (Build and Check run with their minutes, less the time a pause held them; Merge and Live are held, with no counter; a failed check says what, when and for how long a fix session works on it; Live says "waits for the runner" once the clone has main); its Queue rows are read from `~/.pr-watch-dev/queue/tools` like the others, the item in flight first and marked while it is built or checked, out of the queue once it waits to merge or go live. A record that is no JSON, or names a stage, size, kind or builder the window does not know, is red. `tests_job` is the tests job typed (`reader/testsjob.rs`, with the job's runs in `reader/jobs.rs`): its state (running, idle, passed, failed, paused, or off when no `prw-dev run tests` runs), its release, the result, the failed tests (queued as a bug item, already queued, or not) and the SonarQube note; `reader/suitelog.rs` reads a release's suite log (`sessions/suite-<sha7>.log` of the tag's commit and its `.rerun`) on a thread of its own: what failed first, then the last 4000 lines. A tests-job.json that is no JSON, or a log that is gone, is a reason in red. Part 10, 11 and 12 are done. `errors` is the Errors card, typed (`reader/errors.rs`, with `reader/landed.rs`): each error record the triage took (`state/errors.json`), newest first, with what it decided (a kind: bug, already, back, network, known, gone or other) and where it stands now (being looked at, again in the next batch, done, queued, building, shipping, pushed, fixed in vX.Y.Z, fixed and not released yet, parked or dropped), followed from the bug runner's lines of queue.log after the record was taken and from main's commits (kept in `state/.progress-landed.json` by `slow.rs` beside `git fetch`: a subject that is the item's title, or a message that names the record; an item gone from every queue and parked folder was dropped); the counts are handled today, in progress, done and came back in 7 days. No errors.json says "No errors yet"; one that is no JSON, a kind it does not know, a queue.log that is gone and a git call that fails are each a reason in red, counted in the header. `releases` is the Released card (`reader/releases.rs`: PR Watch's releases from queue.log with what each shipped, the commit subjects of main from the tag before it; `reader/boards.rs`: the ticket board's pushes to main with its plugin.json version, and one Devboard row per window start on new code (`state/.board-built`, whatsnew.rs)) with the count of today's; `systems` the systems the daily run found red in the last day (`reader/systems.rs`); the links' address is read once from the clone's origin (`links.rs`, `Board.web`). A git call that fails or a version it cannot read is a reason in red under the rows. `usage` is the Usage, typed (`reader/usage.rs`): the usage figures (`cmds/usage/figures.rs`, kept as JSON by `slow.rs`: the window, the week with its tenths, the calendar, the gate's times and the builds' own use), the gate's rule (`gaterule.rs`: `state/gate.json`, a mode and the number each choice keeps, each its default where the file says none), a wait that holds, the units and the pace line from the calibration, your learned work day, auto (daily)'s pieces and the week hour by hour (`series.rs`); the chart's own numbers (`usage.chart`) are made from it by the window (`chart.rs`). `shares` is each runner's share of the week (`reader/shares.rs`): its sessions' replies since the week's start, from Claude's logs, kept by session id; the Share column says "reading" until every session of the week was read once. A usage line, a gate.json number or mode, a series or a share it cannot read is a reason in red where the figure would be, never 0, and the header counts it. The errors follow rule lives in `reader/errors.rs` only. Part 13 is done: `now` (the header's time, this Mac's), `stuck` (the stuck rows, `reader/stuck.rs`: a runner stopped for a reason, the tests that failed since the last good suite and the item's own failed tests, the bug, tests and Refactor runners stopped or off with items waiting, a lane out of doctors with `doctors::down` saying whether it is down: a runner stopped for a fault or ended with no word, or with a stage stuck; a loop with nothing in its tmux session; not when you switched the lane off (`holds.off`: holds.json's "waiting" and the old `.off-` marks); the watchdog off is no row, Status's Watchdog row says it) and `build_lock` (`reader/originlock.rs`) come typed; a lock file that is no JSON is a reason in red ("Builds: ..."), counted in Status's Read row. Gone from node: `clone_wait`, `origin_lock` and `suite_minutes`, and a runner's `holds`, `waits` and `unstuck`, which nothing read. Part 14 and 15 are done: `prw-dev progress` prints /progress's lines and, with `--json`, what the runner reads; the TypeScript reader (`progress.mjs`, `progress.ts`, `words.ts`, `running.ts`, `stuck.ts`, `doctors.ts` ...) and the agreement test are gone, and `fixtures/read.json` stays until the saved read is made from a state folder (the next part). Part 16 is done: the board's tests draw the day case (`tests/progress/day`), read in their own process; `fixtures/read.json` is gone (`fixtures/usage.json` is the chart's golden input). A paused tests job reads paused, with no result and no release.
- **It acts** by commands (`run.rs`): about thirty run in the window's own process (`cmds/`, listed in `cmds/mod.rs`: `gate-set`, `lane-mark`, `endsession`, `set-setting`, `api-credit`, `antigravity`, the restart (`cmds/restart.rs`), `overlap`, `groom-check`, `usage`, `source`, `mock`, `park`, `priority`, `git-hooks` and every control command; also `prw-dev run <command>`) and the rest by the program's own part, `prw-dev run <words>` (`PRW_BY=board`, so queue.log says a press from the board), one
  after the other on one thread, and never writes a file but its own settings (eframe's: what `board.rs` names) and the read's kept usage, Claude's log places, the finished builds' costs, each runner's share of the week (`state/.board-shares.json`), the notifications seen (`state/.board-seen.json`) and the releases' subjects and the boards' versions (`state/.progress-releases-2.json`, `.progress-boards.json`, node's own format). A command that fails is a line in Notifications. A switch or
  a pick shows what the files say again at the next read. The press and its command: Runners' Pause all `pause`; Resume all
  `resume` while the top Pause is on, else `resume <runner>` for each of the five paused on their own; Stop all
  `stop-all now|after` (a menu); Start all `start`; a row's Pause and Resume and In flight's Pause runner and Resume runner `pause|resume <runner>` (Resume on every row
  under the top Pause), and Pause job and Resume job in the Tests lane's Test runs part `pause|resume tests`; Start `start-<runner>`, Start job `start-tests`;
  Park `queuedir park tools …` on a tools row, else `park - …`; Unpark
  `unpark …`; Restart to update `prw-dev restart <x,y,w,h>`; a row's priority `priority <runner> <title> <level>`; a drag of a row `priority-move <runner> <id> before|after <id>`; Yes `queuedir picture-yes <lane> <id>`; Pause here `pause-at <runner> <id>` (the row menu sends the item id) and Unpause `pause-at <runner>` (Park, Priority and Pause here are a queue row's right-click menu, its tooltip "Right-click: Park, Priority, Pause here"; Unpause is that menu's third entry on the paused row; the paused item's row is amber with a pause mark, "Builds stop before this item"; rows under it fade); Queue it (the Later tables) `queuedir queue-it <lane> <id>`; Mark all
  seen `lane-mark <runner> doneSeen …`; Clear done `errorwatch --clear-shown <ids>`, greyed with "No finished error to clear." while no error is done, and Clear on one finished error's row `errorwatch --clear-shown <id>` (an unfinished error has none); End and Clean up (each asks in a
  menu first; every End is a right-click menu, on runner and other-Claude rows; your own rows have none) `endsession <pid> <session id|runner> …`; Session opens the session's steps under its card, no command (`sessionview.rs`: one row per step, the time when the minute changes, a word, one headline and a chevron for the whole command and result; a running session follows live; a click in its steps selects it (accent border, `Wheel::select`, key SESSION): selected, the wheel scrolls its steps only, also at their top and end; not selected, the wheel goes to the devboard; a click elsewhere or Esc deselects; Close ends it; greyed with its reason on hover while no session of its lane runs: the step's name, or the ps error; Clean up too while nothing is idle); model, effort,
  source and workflows `set-setting …`; API credit and Antigravity `api-credit|antigravity on|off`; "Builds may use"
  `gate-set '{"mode":"…"}'` (whole, workdays or calendar) or one number of the picked choice, `gate-set '{"keep_day":9}'` (a % field: drag, type or its
  arrows, a drag writes once when let go; the corner's Sharp–Soft slider;
  `cmds/gateset.rs`: the gate's file written whole). The picked choice's numbers are a grid under the
  dropdown: a label left, its control right, a hover text per row; the tests job's Log
  reads the suite log itself (no command), its lines opened under the card. Notifications' Dismiss and Mark all seen are kept in
  `state/.board-seen.json` (the newest 1,000), so a restart brings none back. A note is keyed by its event (a failed press by
  its time, a release by its tag and time, a red system by its line), so a later one with the same words shows again. Retry is not in the window: `queuedir retry` takes a queued item, not a parked one.
- **A runner's state word:** the first that fits, one state for all five runners (`reader/runner.rs`): its reason in red
  when the runner could not be read (a ps or a log that failed); "Not running" (amber); "Paused by you · <time>" (amber;
  its own pause, else the top Pause); "Stopping" or "Restarts after this item" while an item builds (amber); "Building", "Shipping", "Running" (green);
  "Waits for room · <time>" (grey pill, no hover); "Waiting" or, on the main runner, "Waiting for an item" (grey). The dot has the word's colour
  (`rowstate.rs`). A lane whose runner was not read says "Not read" in its pill.
- **A lane's pill names its step** (the maintainer, 2026-10-31): "Building · since 04:04", "Checking · cargo", "Pushing",
  "Releasing v1.270.0" ("Merging", "Going live" on the Tools lane), from the first running stage of its flight
  (`lanehead.rs::step`, `tests/lanehead.rs`). Check runs until the scripts parse, cargo passes and the changed files'
  tests pass, and names its step in the reader (`reader/shipping.rs`, `reader/flight.rs`).
- **The lanes' look (2026-10-30, "Queue C2"):** one fold in `cards.rs` draws the title row and a 1 pt guide line under its
  chevron's centre. A lane's parts sit one column in, which is the chevron and its gap, with 10 pt more between lanes. The
  lanes sit half a column in under Lanes, because Lanes holds only folds, and the sessions fold uses the same fold. A 16 pt icon before each lane's name: App features
  a window, App bugs a bug, Tests a flask, Tools a wrench, Refactor a cog; no colour per lane (`lanehead.rs`). While you scroll in
  a lane its header stays at the top, then the part you are in, then the table's column names over their columns; each
  is pushed up by its own end, and the header still folds its lane; a pinned row has no buttons and its column names do
  not sort (`pin.rs`). A column name sorts up, down, then off (queue order); the "#" head takes the sort off too. A queue row shows its place, 1 to N in
  build order (the highest priority first, then the order the rows can build); one that waits for another item has "after <its id>"
  as a grey note after its title, sorts right after that item, and its open text says "Waits for …"; the read gives
  each item `id` and `after` (its unmet needs) for it (`QueueRow::by_needs` in `reader/queue.rs`). The item that builds is under In flight, not in
  Queue (its "Building" row with how long it has built), so the Queue's head counts only the rows that wait. A Priority column
  (2026-12-01) shows each row's priority as a pill: Urgent red, High violet, Medium plain, Low faint. An urgent or high row has a 2 px violet bar at its left edge and a faint violet tint, also when sorted; a lifted row's bar says "high because <title> needs it" on hover. The head counts each level above medium ("2 urgent", "3 high"). Priority is the one thing that puts a row first (no pin since 2026-11-21; the maintainer: "having pin and vip is confusing"). Kind shows for every kind, a bug too (it was blank for a bug on 2026-11-02, "yes, place 1 to 40"; changed 2026-11-04).
- **Row menus (2026-10-30):** the maintainer: "what if we keep only right click menu?" and "without the builds pause
  here line". A queue row draws no buttons; a right-click opens Park, Priority and Pause here; Priority is a submenu of Urgent, High, Medium and Low with the row's level checked (`rowmenu.rs`). A row drags up or down among the rows of its own priority (`dragrow.rs`, `priority-move`); a drop on another priority does nothing, and a table sorted by a column does not drag. The paused item
  is tinted amber with a pause mark and the "Builds pause here" line is gone. A lane the usage gate pauses has the grey pill "Waits for room until 18:12" ("Waits for room · gate looks again 18:07" when
  the gate names no time); its next item's grey mark and note say the same words, and so do the band over the board and Usage's pill, all from `GateWords::hold`; the Usage card says "Next build about
  18:12." (no line otherwise) (`goeson.rs`). Every card reads the gate's hold from `state/gate-held.json` (`since`, `week_reset`, `goes_on`, `next_look`), which only the answer of `usage --gate` writes (2026-11-14); a runner's log line says nothing to the board, and a file whose `next_look` is over two minutes past holds nothing. A runner's End is its row's right-click
  menu. Its row says where it runs and on which model, and what it cost so far, after the state: "busy 10 min · Antigravity ·
  Sonnet 5.5 high · 28.6k tokens so far", or "Claude · Sonnet 5.5 high (Antigravity out till 04:41)" for a Claude session that
  took over from a refused Antigravity one (the date and time when that is not today: "out till Fri 6 Nov 18:41") (the
  maintainer, 2026-10-31: "also would be nice to know what model antigravity is using"). The tail wraps under the row only when the
  measured room is too small; the pid is in the hover of the name and the state. The runner writes each session's source, model, effort and
  out-till in `<answer>.source` when it starts it (`board-window/src/session/mod.rs` `source_of`); a session with none, or one the read cannot
  tell, shows "source unknown" in red. The lane's In flight has a "Runs on" row with the same words.
  Each row starts with its lane or job name ("App features build", "Refactor fix", "Errors triage", "Docs sweep"; `runners.rs`
  `session_name`, also in the Stop now question). A session with a source file and no reply from Claude yet says "no reply yet" in
  grey, where it said red "cost unknown"; red stays for a reply with no cost. A session that no `<answer>.pid` file names has just
  ended: it leaves every list (the maintainer, 2026-11-10: "Lane and job names", "Grey no reply yet").
  The App bugs queue also marks the first row the next release leaves out (not in the `freeze` list of its lane file)
  with a teal tag before its title, hover "Not in the next release"; rows under it do not fade; a sorted list shows none.
- **The week figure** ("This week 71.3 %", pill "8.8 % ahead"): the pill and the week's lines in the charts take their
  colour from the number only (the maintainer, 2026-10-30): red when ahead of the calendar by more than the gate's
  points, amber when ahead, grey when not; never green, which means building. While the gate holds the builds, a grey pill "Waits for room" with the time sits beside it, with no hover.
- **Its panels and texts:** the top is one column (Usage, then Runners). The window keeps for the next start (eframe's storage,
  `board.rs`; nothing else of egui's memory): the cards you folded or opened (a card never touched is as at first), each list's rows pick,
  and the Week or Day pick with its day. A table that shows part of its rows has a footer, "1–4 of 59" with Rows, `<` and `>`;
  a click on it selects it (a 1 px accent border); only a selected table takes the wheel, a row at a time, and the footer follows, and at its first or last page it keeps the wheel, the board does not move; a table with one page, or not selected, leaves the wheel to the board; the first click anywhere in an unselected table (a row, a column head, a page arrow) only selects it and does nothing else, except the Rows menu, which works at once (the maintainer, 2026-11-04 02:07); a click elsewhere or Esc deselects it (`wheel.rs`). Up and Down scroll the board a row, PageUp and PageDown a window less a row,
  Home and End go to the ends; nothing scrolls while a box or field has the keyboard (`board.rs`). An open row has its
  link (`links.rs`): a release's page, or the commit's page for the board's and tools' own releases; a queue item's
  spec; an error's record; In flight's commit once pushed. An open Queue, Parked or Later row shows its item's text as Markdown (`egui_commonmark`; the read
  carries it as `md`); an open Done row shows its item's Markdown, else "No text kept for this item."
- **Its tests:** `tests/run.rs` presses each card's controls into a recorder, `tests/live.rs` reads with a stand-in
  command, `tests/board.rs`, `top.rs`, `usage.rs` and `look.rs` draw the board and press hover, fold, sort and
  resize with egui_kittest; `tight.rs` holds the dense, flat look (DECISIONS: the board window's look). With `BOARD_PICTURES=$HOME/.pr-watch-dev/mockups/board-window` they also save the pictures, at 144
  dpi. The program itself cannot be tried without a window on the screen: `cargo run --example show` draws the saved
  read.

## Lane headings (2026-10-21, 2026-10-24)

The maintainer, 2026-10-21: "group sections in cards by build, bug, test", yes to the mockup
(its picture is gone). The board is one column. The top group comes
first with no heading (the maintainer, 2026-10-21: "sessions and released go into shared, but there will be no shared
heading and no log heading, cause it's on top, the first one"): Usage, Runners, Jobs, Sources, Notifications, Errors, Sessions, Released, Lanes, then Topics and Digs cards. Stuck is a Status popup row. It says "None" when nothing is stuck, and one muted line names the lanes paused by you; a paused lane is not stuck and adds nothing to the count. So is Health, under Builds: it lists each problem once, with the time it began, from `state/healthlook.json`, with its source (Dev or App). Clear it says "No problems" and adds nothing to the Status count. Amber: "1 problem · clears by itself". Red: "2 problems · 1 needs you", and each red row names who moves next. A row goes when its problem clears, and with no file it says "Not looked yet" (2026-12-01).
Then five lanes under Lanes (its card opens with a Size, Shipped, Estimate and Real table over the items shipped in the last 14 days, with, under it, a line chart of the last 30 shipped items' estimate and real (log %) and a bar chart of each one's error, then the median error; its title adds up their waiting, done, parked and later counts and their sums of cost in % of the week), **App features**, **App bugs**, **Tests**, **Tools**, **Refactor** (`board-window/src/lane.rs`), each over its In flight card, its Done, its Queue and its Parked (the cards are
titled In flight, Done, Queue and Parked: the maintainer, 2026-11-08: "done section should be above the queue section"). A heading is an icon, the name, a pill (Building since 04:04, Idle, Waits for App bugs, Paused by you, Waits for room, Not read; "Building" only while a step runs or the runner builds)
and "N waiting, done, parked, later" (and "N urgent" when above 0), with the sum of the waiting items' cost in % of the week after the waiting count (a waiting split item counts one build price per part left, no review price; one being built counts its later parts) (0 too; done green, parked amber, later teal, a 0 dim grey), and a dim rule under it. A click on the heading's words folds the lane to that line,
as a card's title line does; a folded lane draws none of its cards. The Tools lane is folded at first.

- The Tools heading is as the others: the pill, then waiting, done, parked and later (from the Parked part, as every lane's); every lane, Tools too, draws one stepper: Workers − n +.
- The last run of the tests job is in Test runs (since v1.265.28), not in the Tests heading. The lane's title row holds the pill, the counts, and the Workers stepper. In flight is the tests runner (Session, Pause runner);
  a part Test runs under it holds Last run, SonarQube, and Start job, Pause job, Resume job and Log in its title row. The running bar and the list of failed test names went with the card; the suite log has
  them.
- In flight shows a Release version only from a tag that holds the pushed commit. A Push held for bugs says "waits for N bugs". A new try after "its item changed" shows one dim "try N" line for the try before. A commit not yet pushed stays in In flight when the lane starts another item. A pushed item that waits for its release reads "Last shipped <item> <commit> at <time>", with "the tests job releases it" (or "with the next release"), and keeps the item's Parts list. The card of a lane the gate holds has "Waits for room · …" as its top line.
- In flight's Check is a link (a flat button, 22 pt high) once it runs: a press opens its Check log under the card (`checklog.rs`), read on a thread of its own, read again every 2 s while the check runs (a "live" pill), with a step dropdown when the check has more than one log, the failures first and the last 30 lines, or "log removed" when the file is gone; Close log shuts it. Push shows the queue log lines and Release shows the suite and cut logs; Push is plain only with nothing to show. While the runner waits for the cargo lock, the Check says "waits for the cargo lock", not "cargo runs".
- The Tools lane's In flight shows that a long build is alive (since 2026-11-10, when an XL item in 8 parts read "Build 0 min" for half an hour).
  - A Parts row under Size (on every lane's In flight card), for an item built in parts: "Part 4 of 8 · last push 15:48 d4b4406 · 5 pushes today" (`reader/partsrow.rs`). The part comes from the item's own text (`reader/parts.rs`): a "Part N built" line or a list entry that ends "(built)" counts as built, and the part in hand is the "Next, part N" line's when it is above the highest built, else the one after it. A mark inside quotes or code does not count. A running build puts every unbuilt part in hand, because its one session writes them all. With more than one in hand the row names the range ("Parts 6-13 of 13") and In flight shows the item's title alone. A part whose commit lands on main during the build shows done. A part's title comes only from the list on the "Built in N parts" line, or on the next line when the list starts there. The list holds no more rows than that total. With no list, a title comes from the item's "Part N:" line. The pushes are this item's part commits pushed today, each once. They come from the "pushed <commit> to main" lines of queue.log, and only a commit that is one of its parts counts. Last push is that commit's time, the one its row in the list shows. The commit is a link, as on the Commit row. While the fold is open, its title says only "Part N of M". No push today ends the row after the part; an item with no parts has no row. The row is a fold, closed at first. A press opens the item's parts as the board's paged table of 8 rows, on the page of the part in hand (it moves to the new page when the part in hand changes). Once a part is pushed (Merge on), the next part reads "next" with no spinner until its build starts; the last part, once pushed, reads built with its commit (its text is never written again). Its columns are #, When, Commit, Size and Part. A part's commit on main is found by its subject's head, which may be the start of a long title; a commit with the whole title wins over a shortened one. `partslist.rs` is the one drawer.
    Three kinds of line. Done: a green check, the commit's time and link, the words of its "Part N built" line. In hand: the spinner, "in hand since HH:MM", and the plan's "Goal:" line (the part's title when no plan is newer than the last done commit). To come: a hollow mark, "to come" and the title.
    A part with no title in the list "(1) … ; (2) …" after "Built in N parts" shows an empty Part cell (2026-11-15, the dev chat added it; the maintainer picked "Empty cell" for [no-title-1] at 00:40).
    Two reads feed it. Main's commits whose subject or first body line says "<title>, part N" give a done line its commit. A failed git call is a red line under the list. The plan file `state/plans/<lane>-<slug>.md` gives the Goal.
    A Queue row of an item built in parts says its count after its title ("Part 3 of 6 next", "4 parts"; `partsrow::queued`). Open, it draws the same list over the item's text, open at first, the first part not built reading "next"; an item not started says "N parts · none built yet". A press on a part of that list does not close the Queue row, and its rows add no hover text of the row's own. An item whose part is in its check has no Parts row in its Queue row (In flight says that part). A part too big for one build is cut into more parts: the build writes the item's "Built in N parts" line again. One function counts the parts left (`parts_left`): the ship, the tools landing and the card use it.
  - Plan runs with its minutes, "of ~N min" and the model. An ended plan has its minutes, its time span and a link to its session. A plan with no answer is a red "no plan came". The "of ~N min" is the middle of the last plans of that size; each plan answer's size is looked up once and kept in `state/.board-plan-sizes.json`. A reused plan reads "reused the plan" (`reader/planstep.rs`; the maintainer, 2026-12-01: "I want to see the planning").
  - Build shows its real minutes, counted from the start of this build session. `tools-flight build` starts Build afresh at each part and again when the build session begins after its plan (the note "building"): the check, merge, live and done times and the pauses of the part before go (`cmds/toolsflight.rs`). The read takes a stage's end only when it is not before its start (`reader/tools.rs`).
  - Under Build's minutes stands the session's last step and its age, "read items.rs · 20 s ago" (`reader/laststep.rs`: the newest step of the session's `.live` file, a file named by its last part; the age is the file's change time, as a step line holds minutes only). After 5 minutes with no step the line is amber and counts the quiet, "quiet 7 min · read items.rs"; a new step turns it back. A pause stops the count.
  - The lane's head says since when this part builds ("Building · since 15:54"): the same time Build counts from, never the runner's restart.
- Built in 3 parts (2026-10-24: "every section with a queue should have in flight, queue, done (forever until mark all
  as seen), parked (with un park on hover, and park on hover from queue somehow)"). Part 1: the headings, the top
  group, the Tests heading. Part 2: Done in every lane, Mark all seen, "N done" on every heading. Part 3 (built): Parked
  in every lane, Park on a queue row, Unpark, "N parked", and the Parked row gone from Waiting.
- Done, in every lane (part 2): "▾ DONE  4 since you last
  marked   [ Mark all seen ]" (the words on the line under the title while open, as every list's); a row each,
  "10-24 15:30  <title>  <size>  <Sonar>  <commit>", newest first (the size is a pill, then a High or Urgent pill when the item was built first at that priority; read from the item's file, else from its done commit, since a shipped item's files leave the disk), kept until Mark all seen is pressed, never by the day or the
  size of a log; Queue's dropdown, 4 at first. Mark all seen shows folded too; pressed, the card goes at once and the
  time alone is kept in the lane's `state/lane-<lane>.json` (`doneSeen`); nothing else empties it
  (`board-window/src/lane.rs`). An empty Done is not drawn. One read for all five lanes, in
  `board-window/src/reader/done.rs` (its git calls in `donegit.rs`, one `git log` for all five lanes; git's answers are kept until a ref they read moves, so a read with no fetch or push spawns no git): the queue branch's "done: <title> (<sha>)" and
  "part: <title> (<sha>)" commits for the lane, since its last press; never pressed: every one. An app lane's item
  shows once a release carried it live (the next commit on main tagged v…; its commit found by the sha the item names, else by its title, as a push may rebase it), so a tests fix that a features release cut
  counts under Tests; one that waits for a release is not shown yet. The tools lane's item in flight at Live is left
  out (In flight shows it). The rows are a Rust type, drawn with no lookup by name. A read that fails (git, or a mark
  that is no time) shows its reason in red where Done would be, with no Mark all seen, and the header counts it as
  Status's Read row. A hand commit is in no lane.
- Parked, in every lane (part 3): "▾ PARKED  3", a row each,
  "When, Name, Title, Waits for", newest first, Queue's dropdown, 4 at first; an empty Parked is not drawn (the heading
  says "0 parked"). The features, bugs and tests parks are the files in `~/.pr-watch-dev/queue/parked/<lane>/` (`board-window/src/ship/park.rs`), the why as the runner
  wrote it, "parked by you" for a Park. The tools'
  parks are files in `~/.pr-watch-dev/queue/parked/tools/` too ("Parked: <time> · <why>" last; `prw-dev run queuedir park`). The window reads Parked itself, typed, from
  the item files (`board-window/src/reader/parked.rs`, with `items.rs` for the file and its checks): a cut item says
  "cut: <why>", a wait adds " · waits: <a>; <b>", or " · can't check '<text>'" for one it does not know. A file that fails its checks
  shows its reason in red where its row would be and counts in Status's Read row. The row
  under the pointer ends with [ Unpark ] when its text is kept (the
  maintainer, 2026-10-24: "un park on hover"); a click on its last columns puts it back: a tools item through
  `prw-dev run unpark tools <title>` (the file back in `~/.pr-watch-dev/queue/tools/`), the others through `prw-dev run unpark
  <app|bugs|tests> <title> <file>` (its text queued at the queue rule's place). A queue row has Park in its right-click menu (not the item being
  built; the maintainer, 2026-10-30: "what if we keep only right click menu?"); picking it parks the row: tools through `prw-dev run queuedir park
  tools <title> "parked by you"`, the others through `prw-dev run park - "parked by you" <title>` (nothing built).
  Either way the row moves at once (`board-window/src/lanecmd.rs`); an entry whose title is queued again (an Unpark half applied) is
  left out of Parked. No park goes to WORK.md, work.md or main.
- Later, in every lane: read the same way (`reader/later.rs`), newest first, a red line for a file that fails its checks.
- The Runners title counts its rows (`RowState::counts`): "N working" always, green above 0, then "N paused" and "N not running" in amber, each only above 0. The Jobs title (`Jobs::counts`) reads "N running" and "N paused" the same way (the maintainer, 2026-11-14). A job clock it cannot read counts in Status's Read row.
- The Digs card heading counts "running", "waits for the gate", "queued" and "parked", each only above 0. A dig row says what it waits for: "Running · N min" in green with Session and Log buttons, "Waits for the usage gate" with "back <time>" in amber, "Queued" with "next after <topic>", or "Parked" in amber (`digscard.rs`).
- The Jobs card under Runners (`jobs.rs`, `reader/jobrows.rs`) has ten rows. They are Groom, Dig, Docs sweep, release, Docs sweep, full, Doctors,
  Errors triage, Refactor finder, Release cut, Full suite and the Windows and Linux check. A row starts with Pause, or Resume while the job is paused (`pause|resume groom|dig|docsweep|docsfull|doctor|errors|finder|release|systems|tests`).
  Then it has Session, State, Last run, Next run, Run now and Share of use as a percent
  (`reader/shares.rs`). A paused job's State reads "Paused by you · <time>" in amber, and its Next run reads "on Resume".
  The Pause ends no session. The next start waits.
  Next run is each job's rule alone, in words, with no clock time. Groom reads "after an add · DECISIONS news · weekly", Dig "when a topic waits" and Release cut "on a feature, or a fix 24 h old". The Windows and Linux check reads "after each release that changed crates/ · blocks nothing". The Refactor finder's Next run is a day after its last start, then its rule. Its hover names the last weekly model read.
  The release Docs sweep reads "after each release · blocks nothing" and the full one "once a day". No When column carries a cron line, and there is no Timer table. The Settings part has a When label for each Claude job. Groom reads "on news", the Dig "on a waiting topic" and the release Docs sweep "after each release" and the full one "once a day".
  Run now is the flat Restart icon on
  every row (`groom-check start`, `dig start`, `docsweep start` and `docsweep start --full`). Where it cannot act it is greyed. Its hover says why. A
  session runs, or the job starts on its own cause. The doctors, the triage and the finder do (the finder once a day, when the Refactor lane holds under 3 items). Under the table is the card's own
  Settings part (`jobset.rs`, key `JOBSET`, folded at first). It has Job, Model, Effort and Source, one line a job.
  With Source on Antigravity, Model lists the models agy offers by agy's names, and a pick stores agy's value whole.
  Effort lists that model's efforts. A model with no efforts shows "none", greyed, and its hover says "This model takes
  no effort." A stored effort the model lacks is red, as stored. The list is `state/agy-models.json` (`reader/agy.rs`).
  The devboard reads it from agy only while the Antigravity switch is on.
  When it cannot be read, the pickers show the fallback list and their hover says so.
  Doctors reads Idle, or Running while a doctor session runs, as the other jobs do; its hover starts with the count ("Refactor 1 of 3 in 12 h", or "None in 12 h") over a line for every lane (2026-11-08, the dev chat added it).
  An unreadable clock (`state/groom-check.json` or `state/docsweep.json`) shows its reason in red in place of Last run
  and Next run.
  The Groom row's Last run shows the newer of the last sweep and the last move the tick saved (`last` in `state/groom-check.json`): "Moved 3 items to Later · 18:40", "Started a cut of 5 · 18:52" in green while it runs, or "Could not: no free session · 18:52" in red, and then Next run says "at the next look". Hover shows the whole line. Nothing is sent to a chat (2026-12-01).
- "Needs your answer" is /progress only (the group "Waiting on the side" and the inbox are gone, the maintainer, 2026-11-11). The groom has no row, it asks nothing (2026-11-08). `waiting.needs` (`reader/waiting.rs`) is the list
  /progress prints (`progress/lines.rs`) with each lane's parked rows that wait on you. Cut
  items and items waiting for a switch or another item are left out.
  Its why starts "after the switch", or says "waits for" and not "waits for the maintainer" (judged on the words before
  the " · waits: " tail). Those stay under Parked, with their why. A list that cannot be read is counted in the header.

## The Tests lane (2026-10-22)

The maintainer, 2026-10-21: "I basically want to take the tests from the bug runner queue and put them in a separate
runner to run in parallel, and not pile up", yes to the mockup. The tests runner (tmux `pr-watch-testfix`, README "The
tests runner") has a lane of its own, under the App bugs lane and above the Tools lane: its In flight
card over its queue (since 2026-10-24 titled In flight and Queue, under the Tests heading) (`board-window/src/lane.rs`; its stages are the typed `StageName`). It is the bug runner's card in every way but its words: its state in the pill,
"Nothing builds or ships now." in an empty In flight, "Nothing queued." in an empty Queue, its own [ Pause ] and
[ Session ], a row in the Runners table ("Tests") and a line of its own under Running now in /progress ("Fixes"). It has no Watch card. The Mac's load never
holds it (the maintainer, 2026-10-22). Its queue is read from `~/.pr-watch-dev/queue/tests/`, its runner block as the bug runner's (`reader/runner.rs`, tmux
`pr-watch-testfix`, its stop in the holds, `.testfix-idle`, its lines "[testfix] "). The lane headings (App features, App bugs, Tests,
Tools) are another item. SETTINGS is runners only: a row per runner named by lane (App features, App bugs, Tests, Tools, Refactor) with Plan and Build model and effort, Source, Runs on (This machine or Cloud, stored `mac` or `cloud`; it said "Mac" before the maintainer, 2026-12-05, 01:47: "runs on Mac? I'd rather it say 'This machine' or 'Local(ly)' whatever fits best"; the chat picked "This machine") and Workflows (`set-setting <job> <model|effort|source>
<value>`); the jobs are in the Jobs card Settings.
The Sources card has editable Plan and Build tables under the switches. The default for both is six steps (since 2026-12-04). A step's Source dropdown has six entries, in this order: Antigravity Claude subscription, Antigravity Gemini subscription, Claude subscription, Claude API credit, Antigravity Claude API, Antigravity Gemini API. Each row is one step with Source, Move up, Move down, and Remove step controls, and no Model column: a step runs the model of its own source's By size cell. Each table has an Add step dropdown under its rows, followed by one foot line (`set-order`). Add step inserts before any Claude subscription so the new step runs, and steps after a Claude subscription say Never tried. Under the orders, the card shows one skip line for each excluded model still named in Plan, Build, a job, or a runner. Below the skip lines sits a striped Excluded table with one row per source. Antigravity starts with `gemini-4-hydrogen` excluded. Each excluded model has a remove button, and each row has an Exclude dropdown that runs `set-order exclude`. Every Source dropdown starts with Order, and model dropdowns hide models excluded on that source. There is no Equal levels table (removed 2026-12-04). The Antigravity switch's line lists, per source, a rest ("Claude subscription refused, back 14:20") and a missing key ("Gemini API, no key in the keychain").
The Errors card shows each open flow signal first, as a row with Level "flow" and State "Watching", read from `state/flow.json`. It has no Clear and goes when the move looks right again. The heading counts it ("1 flow signal"), and "in progress" leaves it out. A cloud build that was blocked is one error row from queue.log (2026-12-01).
Under the Antigravity switch, amber: "Switched off today 14:25" and "A session ran on the Google sign-in. Turn it on only with an API key." It is read from `state/antigravity-off.json` and goes when the switch goes on. While the API credit rests the credit line has a second line: "Sessions run on the subscription meanwhile."
The Sources card has an Antigravity switch. While the key rests, its row says "Key refused, billing, back 22:45" (on the sign-in, "Sign-in refused, rate limit, back 22:45"). It says
"rate limit" for a 429, and no reason when none is known. On another date it says "back Fri 6 Nov 22:45". On the key, with the switch on and no key in the
keychain it says "No key in the keychain", and the source counts as off. It has no Quota link. A key has no quota to read, and nothing runs `agy -p "/usage"`
(2026-11-26). A runner picked on Antigravity that cannot run (the switch off, no key, or the key resting) shows
Claude subscription, with no line under its row: its Source's hover says the pick and until when. By size sits under the table. A Source dropdown above it has the six sources in the order above (it opens on Claude subscription), and the table below shows the picked source's cells; the pick lives in the board's memory, not in a file. It has a Plan row, a Build row and a Review row, S M L XL across under the runners' columns. Each cell is a model picker over an effort picker. The model picker lists the models of the picked source: the Claude models for Claude subscription and Claude API credit, agy's `claude-` ids for the two Claude sources, and agy's `gemini-` ids for the two Gemini sources, with the Orchestrators on the Gemini subscription only. Review sets M, L and XL; S has no review (since v1.375.0). It is saved in sessions.json's
`bySize` as `{<source word>: {plan:{…}, build:{…}, review:{…}}}`, each cell `{model, effort}` (`set-setting by-size <source word> <plan|build|review> <size> <model|effort> <value>`). An old bySize of `{plan, build, review}` on top is read as the Subscription table and moved to six tables at the first start. The By size hover on a runner says "By size, Claude subscription: ...". A runner off
the subscription, on the API credit or an Antigravity step that runs, spends none of the Claude week, so its lane has no week line and leaves the gate's room (the filter is `off_subscription` in `room.rs`; the dev chat changed it from Antigravity alone on 2026-11-22).

## The menu bar icon (2026-11-14)

`prw-dev tray` shows an icon in the menu bar (the maintainer, 2026-11-14: "Yes, queue it"). The menu, top to bottom:

- One grey row for each lane: its name and its state, the words of the lane's header ("App bugs · Not running" when its runner does not run).
- Open the devboard.
- Pause all, or Resume all while every runner is paused. Grey while nothing runs.
- Stop all (Stop now, After the current items), or Start all while nothing runs. Stop now opens the window and asks its question there.
- Stop all and quit, or Quit while nothing runs. Stop all and quit asks first, with the words of the Stop now question.

The icon has three looks: lit (some runner runs), the pause bars (all are paused by you) and dim (none runs).
Cmd+Q closes only the window; the icon stays. The window starts a tray when none runs (it does not boot the runners).
