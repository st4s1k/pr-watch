# The watchdog fixes whatever goes wrong, in every lane

The maintainer (2026-10-08): "why is in flight red?", "yes" to a step far past its usual time showing as stuck, then "I
want to be out of the loop if possible, I have a few levers of control, pause, model, effort, asking you to add items to
the queue, but fixing is your responsibility, or rather orchestrators responisiblity, the main runner", then, on a rule
limited to unsticking runners, "too narrow of a rule". Who does what: `runner/charter.md`.

## The lanes and their trouble

tmux `pr-watch-watchdog` (`prw-dev run watch`, in `board-window/src/watchdog/`: the look and the loop are `mod.rs`) looks once a minute at each lane: the runner, the bug runner, the
tools runner, the tests job, the errors loop and the health loop (`lanes.rs`, from the lanes table in `board-window/src/reader/doctors.rs`: each lane's
tmux session and its own lines in queue.log, split as the dev board splits them). What the watchdog does about trouble is `trouble.rs`. `Standing::judge` in `board-window/src/standing.rs` decides every stage, wait, and stop. The watchdog, dev board, and health check all call it on `state/standing-<worker>.json` and `state/standing-<worker>-ship.json`. With no standing file from the current run, each reader falls back to the log text and `board-window/src/reader/hang.rs`:

- **A stop** of a runner that is not the maintainer's (`stopped (STOP …)`): one
  doctor session, then the runner starts again (the feature and the bug runner: the commit the doctor names first).
- **A release that failed** (`  release vX failed`): one doctor session fixes its cause, then the watchdog cuts it again
  (`prw-dev run release again` in its lane, under the ship lock, in tmux `pr-watch-release-again`: the watchdog never waits
  for the lock), never left for the next ship.
- **Stuck**: a stage or session past three times its usual time, at least 10 min, with no new line from its lane
  (`board-window/src/reader/hang.rs`, the board's rule too). A Claude session (a build, a fix, a rebase, a triage) is
  stuck only when its steps stop too: the newest step in its `<answer>.live` (live.py's) is a sign of life, as a line
  is. A build that reviews its diff writes no line for 20 min, but a step every minute (three false alarms on
  2026-10-08, each a doctor spent). A suite's sign of life is its report file (the tee of tests/run.sh, found by the
  tee in the tests job's processes): a slow suite that still writes is not stuck (2026-10-20: 54 min under load 45,
  a doctor sent, though it moved). The Mac's sleep is no run time and no quiet time: a stage is stuck only after
  three times its usual time awake. Claude's service stalling is no stuck session: when no Claude session's transcript
  (`~/.claude/projects/*/*.jsonl`) was written since the stuck one went quiet, the watchdog notes "Claude is not
  answering, waiting" once in queue.log and sends no doctor until some session moves (2026-10-19: all sat silent
  11:19–11:40 and a doctor spent one of three tries). On 2026-10-08 the lid was shut 04:34–10:56 and the watchdog called the tests job's
  suite stuck at "52 min (usually 15 min)", most of it asleep, twice. At each look the watchdog notes how long the Mac
  has slept since it started (`state/.mac-sleep`, a line a look, the last 24 h; `board-window/src/watchdog/sleep.rs`);
  between two notes the sleep is spread evenly; a reading up to 1 min lower than the last is the clock's drift, and a
  failed reading keeps the notes as they were. Dark wake counts as sleep too: on 2026-10-14 the lid was closed at
  03:49 and from 04:21 to 07:00 the Mac stayed awake with no screen, about 5 times slower; both clocks counted it as
  awake, so the suite looked stuck and got a doctor. A look that finds no Graphics in `pmset -g systemstate` adds
  its time awake, at most 5 min, to the dark wake noted in `state/.mac-dark` (`board-window/src/watchdog/dark.rs`); the sleep
  noted is the clocks' plus it. The tests job reads the same: a full run or a rerun the Mac slept through over 1 min
  does not count, and the suite runs again. The stuck line, the doctor's prompt and the board give the time awake.
  The board reads the same notes, so it knows the sleep up to the watchdog's last look. The usual times come from the last ships and builds in
  queue.log: a ship's Check (its build's READY to "parses"), a fix session, Push, Release, a build, the tests job's
  suite, a triage; a health check (`prw-dev run health-check`) running past 10 min. A ship's stage comes from its process
  (`prw-dev run ship <sha>`) and the lines since it started. No hang: a push that waits for GitHub, a fix session cut by the
  usage limit, a session that waits for quota room (its clock starts again at its resume line), a ship stage that waits for the builds disk compact (queue.log "waits for the builds disk compact", and its clock starts again at its "waited its turn" line), a push or release while another process holds the ship lock, a ship stage right after its lock wait ends (the watchdog keeps when it last saw this lane's own ship wait on a lock, lane mark `waited`; a lock another lane holds that this ship does not wait for counts for nothing; the stage's clock starts again at the "waited its turn" line), and a Check in line while
  another holds the cargo lock (a holder that runs outside the lane's own tree: another runner, the tools runner, the release cut or a
  push by hand; a holder that is gone is no reason to wait), a Claude session (a build, a
  fix, a rebase, a triage) while the sessions are held (a Pause, the health check red), the tests job after "tests vX:
  no checkout, trying again" (no suite runs: that line ends the run; 2026-10-09 a doctor was sent for one). A runner
  paused by you (the top line's Pause or its own, in `state/holds.json`) gets no doctor at all until Resume; so does
  the tests job paused on its own (its own Pause in the holds: it is not started again either), not under the top line's
  Pause (its suite still runs to its end). One doctor session gets the
  lane's processes and ends the hung one; still stuck after it, the lane restarts (a ship that hung ships first:
  `FIRST=<sha>`; nothing built is lost; a stop asked for stays). One hang gets one doctor, known by its ship's
  process or its line's time (`state/.watchdog-stuck`); the next ship of the same commit is another, and so is a
  session that went on after its doctor and stops again.
- **Gone with no word**: a lane it saw running (`state/.watchdog-up`; the tests job whether seen or not, whatever
  tests-job.json says: 2026-10-15, it ended at 03:08 and v1.172.9 and v1.172.10 had no full test run) whose tmux session ended while its newest line of
  its own is no stop (the steps under a stop, a doctor's push after it, do not count) starts again, no doctor. One
  turned off by `stop-tests`, `stop-errors` or `unwatch` (a wait "switched off" in the holds, gone at `start`) or in a planned restart
  is left; a runner is looked at again after a push, ship, fix or park run by hand.

Each lane has at most 3 doctors (or starts) in 12 h (the lane's `tries` in `state/lane-<lane>.json`); the 4th is "left for the maintainer". The dev board's Stuck says each lane out of them in a line: "tests
job: 3 of 3 doctors used, next free at 17:09" (its oldest try in the 12 h, plus 12 h), amber while that lane runs, red
while the watchdog would see it gone (its tmux session ended, not turned off by you, not restarting, no step by hand
running for a runner) or stuck (the same rule, `lanehang.ts`); the line goes when a try ages out (the maintainer,
2026-10-08: "yes, queue it"). queue.log says "left for the maintainer" once for each outage of a lane. It says that
again only after the lane ran or restarted and then ran out of doctors again. If the Mac refuses a new process (os error
35), the watchdog gives the try back and does no restart for 10 min (`state/.spawn-refused`).
A doctor has no usage gate: the account's limit only, then again once it resets, not counted; at most 30 min
later, since the watchdog looks at no lane while it waits. A login failure (`state/login-failed`, `login.ts`) is the same, with no
wait: the doctor is again, not counted, and its next session starts once the login works. A lane that stopped while it is there gets
no doctor: it starts again and waits for the login.
What went wrong before the watchdog first started, or while `unwatch` had it off, is settled by whoever started it
(the lane's `seen` in `state/lane-<lane>.json` holds the last handled line itself, so a change in how the board splits the lanes finds nothing twice; gone at `unwatch`). After the dev board's Stop nothing starts again.

## The doctor

`doctor.rs`: one session in ../pr-watch, its prompt opened by `runner/charter.md` (every runner session's is: build,
tools build, fix, rebase, triage, groom). It names what went wrong, the log's last 40 lines and what it may do; it fixes
the cause where it lies: PR Watch's scripts as an S · bug item for the bug runner (`runner/queue-add.py --force`), the
tools as a tools item in work.md's queue, never the tools' scripts by hand. It ends `READY <sha> doctor · …`,
`READY - doctor · …` or `FAILED doctor · …`. Its own queue.log lines start "watchdog: ", so they are no lane's.

queue.log says each step as "watchdog: <lane> <what went wrong>: <what the doctor did>":

    watchdog: the bug runner Check stuck 3 h 52 min (usually under 1 min): a doctor session is on it
    watchdog: the bug runner Check unstuck (it ran 4 h): ended the hung parse check (pid 4242)
    watchdog: the runner release v1.80.0 failed: bin/release.sh's tag step fixed; cut again
    watchdog: the tools runner stopped with no word of its own (last: start: x): started it again
    watchdog: the tools runner ended by SIGTERM from outside: its build session 4242 ended too: started it again

## The process count

The Mac gives one user a limited number of processes (`kern.maxprocperuid`, 5,333 on the maintainer's Mac). When the
table is full, nothing can start until a reboot. `pressure.rs` counts the user's processes at each look.

- At 60 %, each runner with more than 1 worker goes to 1. The watchdog then starts no session, looks at no lane and
  does no auto-scale. No runner starts a session or a cargo run of its own, and each says why it waits. A session that
  already runs goes on. queue.log gets the 10 process names with the most processes, once. Each name has its count and
  its main parent.
- At 80 %, all runners pause (`process count high`), and test-sweep removes what dead tests left. The board says "Paused
  by the watchdog" and shows 1 stuck row for it.
- Below 50 %, the runners resume and get their workers back. The watchdog lifts only its own pause. A pause that you
  made stays.

## The flow look

The watchdog also watches PR Watch's flow, not its runners (the maintainer, 2026-10-21: "a monitoring of some sort, to
catch bugs in flow in time"). `flowlook.rs` runs after each look, at most once per 10 min (`state/flow.json`
keeps the time). The signals are pure (`signal.rs`); no AI runs except the one short send.

The contract with PR Watch is two of its public words (`prw <word> --json`, version 1; the app item
mac-wait-and-flow-watch-read-prw):

- `prw tables --json` prints `{"version":1,"tables":[{"name":...,"rows":[...],"states":[{"id":...,"word":...,
  "owner":...,"limit":minutes|null,"end":false}]}]}`.
- `prw state moves --since <day> --json` prints `{"version":1,"moves":[{"at":"<UTC time>","tbl":...,"key":...,
  "from":...,"to":...,"by":...,"version":n,"refused":bool,"why":...}]}`. The day is yesterday's in UTC, as prw reads it, so up to
  48 h come back; a signal still looks back 24 h.

Two signals, from the moves and the tables, no rule per case:

- Refused: a move prw marks refused in the last 24 h, its key not moved on since.
  "Flow: shop#111/f2 settled → asked by session (finding)".
- Late: a key's last move (a refused one did not happen) put it in a state past that state's limit.
  "Flow: shop#110 Conflicts with main 5 min (limit 3), owner you".

Three signals of the old state-machine.log reads are gone (the maintainer's yes is needed to bring them back): "missed"
(prw tables have no expected next step), "truth" (GitHub or Jira against a kept state; prw has no such column) and
"would refuse" (prw has only moves that were refused).

A signal closes when its key moves on. `state/flow.json` is `{at, failed, signals}`. A read that fails (prw missing, an
exit code, no JSON, another version, no list) is one queue.log line, "watchdog: flow: <reason>", said again only when
the reason changes; the signals stay as they were and are not told again. The Mac's sleep never counts as time in a state (`reader/sleep.ts`, as the stuck rule). A table field of the wrong kind is left out, never a stop of the watchdog (a look that throws is one queue.log line, "watchdog: cut or flow look failed (<why>)").

One message to `pr-watch-dev` (by its name) per look with something new, one
line a new signal, once: said stays set. A session that is not there, or a send that fails, leaves them unsaid for the
next look and writes "watchdog: flow: pr-watch-dev not reached (<why>)" to queue.log. A message held for an approval
counts as said. The dev session triages (README.md, the flow watch).

## The health look

`healthlook.rs` runs after the flow look, at most once per 10 min. It reads `control::health::problems` (the dev health, in
this process; only owners maintainer and dev session) and `prw health --json` (the checks that are not green; exit 1 is a read).
A problem's key holds no time (`dev: <rule>: <what>`, `app: <id>: <level>`). `state/healthlook.json` is `{at, failed, told}`.
Each new key is told once, one line, in one message to `pr-watch-dev`; one that clears leaves `told` and is told again when it
comes back. One row for each key: a new key keeps the time of its log line, else the time of the first look. A parked or clone problem holds only while the item is parked or the clone lacks main. A lane with some of its workers down is one row, "Tools: 1 of 3 workers running", only while the watchdog restarts them (amber); a worker down with no restart has its own lane row. A read that fails is one queue.log line, "watchdog: health: <why>", said again only when it changes. A chat not reached is one line on each look that has something to tell.

## The three systems' run

The watchdog starts `prw-dev run systems-day` after each release, at the first look after a new tag (`daily.rs`; `state/.watchdog-systems` keeps when it last started; its own Pause `systems` holds it)
in tmux `pr-watch-systems`, with the Refactor lane's tag in queue.log, and never waits for it: the run on the github.com copy
takes up to an hour when a machine is off (the maintainer, 2026-10-29: "yes to all five and the split": a Refactor item ships
on this Mac's cargo, the other systems run after each release, on main's head). `board-window/src/cmds/systemsday.rs` fetches origin/main and
runs `systems_check` on its head when it changed a file under `crates/` since the last run (`state/.systems-day` keeps
that head; none yet: every file of `crates/`). A system that fails is one line, "systems <sha7>: fails on windows", which the
dev board turns into one amber notification for each system and sha; one that does not answer is "systems <sha7>: no answer
from linux (log …)" and nothing more. A fix item in the Bugs lane (S · bug, titled "windows fails on <sha7>.", queue-add
`--force`) is queued for each red system only when `QUEUE_FIX_ITEMS` in `cmds/systemsday.rs` is on; it is off (the maintainer:
"I wanna see as much progress as possible on mac first"). A run that dies keeps no head, so the next day runs it again; a
second run on the same sha asks and queues nothing. A look that throws is one line, "watchdog: systems look failed (<why>)".

## The build files' net

Each look runs `target-sweep net` (README.md, "Build files"), at most hourly. It deletes a work folder's or agent
worktree's `target/` idle 24 h. Under 30 GB free it deletes any that is not in use, checked again just before each delete. Each delete says the GB in queue.log.

## The Sonar net

Each look stops the SonarQube container (`docker stop -t 60 sonarqube`) when prw-dev has not used it for 60 min, no scan runs, the tests job is not running, and every lane waits or has no work.
It says `sonar: stopped idle` in queue.log; `sonar-up` starts it again.

## GitHub security and quality alerts

`alerts.rs` polls `st4s1k/pr-watch` once an hour for open alerts from code scanning, Dependabot, and secret scanning.
Code scanning hits group by rule ID and top-level path so repeated workflow hits queue one `S · bug` item.
Workflow and `dev/` alerts route to `tools`; app and `Cargo.lock` alerts at moderate or higher severity route to `bugs`.
Dedupe checks `state/github-alerts.json` and open, parked, and done queue items.
Secret scanning alerts never queue a fix; each records one devboard notification with its alert number and URL.
On HTTP 403 or 404, the endpoint logs and notifies once and backs off for 24 hours instead of repeating every hour.

## Live at once

The watchdog has no item to finish. Its code is the program's own file: at a new build of `prw-dev` it says so and
starts again in its own tmux pane (`tmux respawn-pane`). A changed `.ts` file no longer restarts it. `prw-dev run restart` restarts it at once, never after the
lanes (one may be stuck), unless its doctor works or `unwatch` turned it off. A look that fails in the program is said once
in queue.log, and the watchdog tries again in 2 min.

## The In flight cards

- The board reads the ship that runs (`prw-dev run ship <sha>`, its sha and how long) as it reads a release: a ship
  with no line yet shows its own Check running since it started ("scripts being parsed · since 22:08"), never the last
  ship's.
- A stuck stage is amber: "◷ Check  stuck 3 h 52 min  (usually under 1 min) · the watchdog is on it" ("the watchdog is
  not running" when it is not, "the watchdog gave up" once it left it for the maintainer), a line a stage even on a wide
  pane; the card's edge amber. Red stays for a runner that stopped; amber is the watchdog's, never a request to the
  maintainer. A push or release that waits for the other runner's turn, a check that waits for the tests job's run, or a session while paused, is not stuck.
- For an hour after the watchdog's "unstuck" line: "✓ Unstuck at 02:31 (Check ran 4 h)" on that runner's card.

## The Refactor lane's finder pass

The watchdog starts `prw-dev run refactor-find` once a day (`state/.watchdog-finder` keeps when) in tmux `pr-watch-finder`
(the maintainer, 2026-11-08 00:32, "go!" to the rename item that names it). `board-window/src/cmds/refactorfind.rs` does nothing while the
Refactor lane holds 3 items. Under 3, it fills the lane to 3 S items (a lane with 2 gets 1). Each item names its gain as a number.
It reads five code-health measures and they take turns, the worst of each first.
- Long functions and complex functions, from clippy.
- Unused dependencies per crate, from cargo machete.
- Clippy pedantic lints counted by name, and the biggest `.rs` files under `crates/`.

The `Optimizer` job handles dev traces, app spans from `prw logs spans --json`, and slow cargo tests (`board-window/src/cmds/optimizer/`, tmux `pr-watch-optimizer`, `.watchdog-optimizer`). It runs once a day and at log rotation, each time in that tmux session.

Once a week, after the measures, one model session reads the three worst crates. They are the crates the readings name most. A function,
file or strays reading names the crate it lies in. A slow check or a lint names none. The session finds what counts miss and writes at
most 3 items. `state/.finder-read` keeps when the last read ended. A read cut by a limit, the network, the login, the API credit or a Stop stamps nothing, so the
next day's pass tries again. An item is queued when its lane is refactor or bugs, its Gain line has a number and it has a
`Follows: DECISIONS` line that names an entry DECISIONS.md holds. A found bug goes to bugs. Else queue.log says why it was not queued. The model's items come on top of the fill,
so the lane may hold up to 6 that week. The job key is `finder` (Refactor finder in Jobs). It runs on Fable at high till set, and on Fable's limit it
stops and waits for the reset. Its own Pause holds the pass and the start of the read; a read that runs finishes. No runner's Pause holds it.

An add that queue-add refuses ("already queued") leaves its room to the next. A measure with no number queues no item. An item
changes no behaviour: the tests pass unchanged.
