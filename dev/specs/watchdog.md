# The watchdog fixes whatever goes wrong, in every lane

The maintainer (2026-10-08): "why is in flight red?", "yes" to a step far past its usual time showing as stuck, then "I
want to be out of the loop if possible, I have a few levers of control, pause, model, effort, asking you to add items to
the queue, but fixing is your responsibility, or rather orchestrators responisiblity, the main runner", then, on a rule
limited to unsticking runners, "too narrow of a rule". Who does what: `runner/charter.md`.

## The lanes and their trouble

tmux `pr-watch-watchdog` (`runner/ts/watchdog.ts`) looks once a minute at each lane: the runner, the bug runner, the
tools runner, the tests job, the errors loop and the health loop (`devboard/hooks/reader/watchlanes.ts`, from the names in `lanetable.ts`: each lane's
tmux session and its own lines in queue.log, split as the dev board splits them). Trouble (`trouble.ts`; a stage or
session stuck: `devboard/hooks/reader/lanehang.ts`, which the board reads too):

- **A stop** of a runner that is not the maintainer's (`stopped (STOP …)`) nor the end (`the queue is empty`): one
  doctor session, then the runner starts again (the feature and the bug runner: the commit the doctor names first).
- **A release that failed** (`  release vX failed`): one doctor session fixes its cause, then the watchdog cuts it again
  (`run-queue.sh release` in its lane, under the ship lock, in tmux `pr-watch-release-again`: the watchdog never waits
  for the lock), never left for the next ship.
- **Stuck**: a stage or session past three times its usual time, at least 10 min, with no new line from its lane
  (`devboard/hooks/reader/hang.ts`, the board's rule too). A Claude session (a build, a fix, a rebase, a triage) is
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
  has slept since it started (`state/.mac-sleep`, a line a look, the last 24 h; `devboard/hooks/reader/sleep.ts`);
  between two notes the sleep is spread evenly; a reading up to 1 min lower than the last is the clock's drift, and a
  failed reading keeps the notes as they were. Dark wake counts as sleep too: on 2026-10-14 the lid was closed at
  03:49 and from 04:21 to 07:00 the Mac stayed awake with no screen, about 5 times slower; both clocks counted it as
  awake, so the suite looked stuck and got a doctor. A look that finds no Graphics in `pmset -g systemstate` adds
  its time awake, at most 5 min, to the dark wake noted in `state/.mac-dark` (`runner/ts/darkwake.ts`); the sleep
  noted is the clocks' plus it. The tests job reads the same: a full run or a rerun the Mac slept through over 1 min
  does not count, and the suite runs again. The stuck line, the doctor's prompt and the board give the time awake.
  The board reads the same notes, so it knows the sleep up to the watchdog's last look. The usual times come from the last ships and builds in
  queue.log: a ship's Check (its build's READY to "parses"), a fix session, Push, Release, a build, the tests job's
  suite, a triage; a health check (runner/ts/tools/health-check.mjs) running past 10 min. A ship's stage comes from its process
  (`node cli.mjs ship <sha>`) and the lines since it started. No hang: a push that waits for GitHub, a fix session cut by the
  usage limit, a push or release while the other runner holds the ship lock (its turn comes; a holder that is no
  runner's, a cut or a push by hand, may be stuck itself: its doctor is told who holds it), a Claude session (a build, a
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
2026-10-08: "yes, queue it"). A doctor has no usage gate: the account's limit only, then again once it resets, not counted; at most 30 min
later, since the watchdog looks at no lane while it waits. A login failure (`state/login-failed`, `login.ts`) is the same, with no
wait: the doctor is again, not counted, and its next session starts once the login works. A lane that stopped while it is there gets
no doctor: it starts again and waits for the login.
What went wrong before the watchdog first started, or while `unwatch` had it off, is settled by whoever started it
(the lane's `seen` in `state/lane-<lane>.json` holds the last handled line itself, so a change in how the board splits the lanes finds nothing twice; gone at `unwatch`). After the dev board's Stop nothing starts again.

## The doctor

`doctor.ts`: one session in ../pr-watch, its prompt opened by `runner/charter.md` (every runner session's is: build,
tools build, fix, rebase, triage, groom). It names what went wrong, the log's last 40 lines and what it may do; it fixes
the cause where it lies: PR Watch's scripts as an S · bug item for the bug runner (`runner/queue-add.py --force`), the
tools as a tools item in work.md's queue, never the tools' scripts by hand. It ends `READY <sha> doctor · …`,
`READY - doctor · …` or `FAILED doctor · …`. Its own queue.log lines start "watchdog: ", so they are no lane's.

queue.log says each step as "watchdog: <lane> <what went wrong>: <what the doctor did>":

    watchdog: the bug runner Check stuck 3 h 52 min (usually under 1 min): a doctor session is on it
    watchdog: the bug runner Check unstuck (it ran 4 h): ended the hung parse check (pid 4242)
    watchdog: the runner release v1.80.0 failed: bin/release.sh's tag step fixed; cut again
    watchdog: the tools runner stopped with no word of its own (last: start: x): started it again

## The flow look

The watchdog also watches PR Watch's flow, not its runners (the maintainer, 2026-10-21: "a monitoring of some sort, to
catch bugs in flow in time"). `runner/ts/flowlook.ts` runs after each look, at most once per 10 min (`state/flow.json`
keeps the time). The signals are pure (`runner/ts/flow.ts`); no AI runs except the one short send.

The contract with the app (the app item "Every ticket and PR move is one line in state-machine.log, and each state has
a time limit and an expected next step in its table" must print it): `pr-watch-ctl.sh states --json` prints

    {"log": "<full path of state-machine.log>",
     "tables": [{"name": ..., "rows": [{"from": [null|state...], "to": ..., "by": [...]}],
                 "owners": {state: [words, kind]}, "labels": {state: words},
                 "limits": {state: minutes}, "expects": {state: [[table, state, minutes], ...]},
                 "truth": {state: [fact, ...]}}]}

An expected state may be several, split by `|` ("merge|story|asked"): any of them counts, the line names the first.

A log line is "<time> [would refuse |refused ]<table> <key>: <from> → <to> by <who> v<n>[ · <why>]"; the why names other
keys in full as logged ("· shop#109 merged", "· ABC-101"). Output that is no JSON with a `tables` list means no tables
(the command prints its usage today): the log is then `state-machine.log` in PR Watch's state folder.

Four signals, from the log, the tables and the app's own files, no rule per case:

- Refused: a move marked "would refuse" or "refused" in the last 24 h, its key not moved on since.
  "Flow: shop#111/f2 settled → asked by session (finding)".
- Late: a key's last move (a refused one did not happen) put it in a state past that state's limit.
  "Flow: shop#110 Conflicts with main 5 min (limit 3), owner you".
- Missed: a move's state expects a later move in some table and it did not come in its minutes: no move of that key, of
  a key the first move names, or naming the first move's key. A move after its key's previous move counts, not only
  one after the expecting move (a step logged just before the Merged line). A move whose why says "waits for <key>"
  expects nothing: the merge of a ticket's last open PR carries the expects. "Flow: ABC-101 pr Merged 09:03, no step
  finishing after 10 min".

- Truth: a kept PR or ticket step that GitHub or Jira contradicts (`runner/ts/flowtruth.ts`; the maintainer,
  2026-10-28: "stuck flows and unfulfilled expectations of the state flow in my prs and my tickets relative to
  GitHub/jira states, all of those could be coded"). The facts come from PR Watch's state folder, no API call. GitHub,
  per kept PR (`myprs/states.json`, "pr"), from `dashboard-cards.json`: in the repo's open PRs of mine the facts are
  "open", plus "conflicts" (mergeable CONFLICTING) and "failing" (ci red); not there: "merged" when `merged/read.json`
  has it, else "gone". Jira, per kept step (`tickets/states.json`, "step"): the `category` of its row in
  `tickets/read.json` (new, indeterminate, done), its `status` as the words. A state's `truth` lists the facts it
  allows; a fact it does not list is the signal, a state not in `truth` is not checked, a table with none gives none.
  A side whose file is over 10 min old is skipped (unknown, no signal). The app's two checks write at different
  times, so a truth signal is told only on the look after the one that first saw it (10 min later, still true).
  "Flow: shop#108: the app says In review, GitHub says merged". The watch also queues it as an S · bug item
  (`flow-truth-<table>-<key>`, title "<key>: the app says X, GitHub says Y."), unless that title is queued already; a
  refused add is one queue.log line, "watchdog: flow: not queued (<why>)".

The first three look back 24 h; a missed one also closes when its key moves on; a truth one closes when the facts
agree again. The Mac's sleep never counts as time in a
state (`reader/sleep.ts`, as the stuck rule). A look whose states command failed keeps the last look's late and missed
signals as they were (not told again); a table field of the wrong kind is left out, never a stop of the watchdog (a look
that throws is one queue.log line, "watchdog: cut or flow look failed (<why>)"; a parked look that throws: "watchdog: parked look failed (<why>)").

**The parked look** (each look; `runner/ts/parkwaits.ts`, `devboard/hooks/reader/parkwait.ts`): a parked item whose `Waits:`
lines are all met goes back to its lane, its Waits cleared (`queuedir.mjs` `unparkAll`, by "the watchdog"). Kinds:
`state machine step N` (met when done/ has `sm-stepN` or `sm-stepN-...` and none is queued or parked), `maintenance mode`
(the file `state/MAINTENANCE`), `the maintainer's word` (never by itself). One line a condition, "Moved to queue: N items
(<condition>)", in queue.log and to pr-watch-dev. A wait it cannot read keeps the item parked (its Parked row says "can't
check '<text>'"); a move that fails is one Errors row, tried again at the next look. An item with no Waits is left alone.

`state/flow.json`: `{at, day, signals: [{id, key, kind, table, state, since, first, said, line}]}`. A signal closes when
its key moves on, and is dropped. One message to `pr-watch-dev` (by its name, as `devboard/hooks/sessionname.ts` keeps
it) per look with something new, one line a new signal, once: said stays set. A session that is not there, or a send
that fails, leaves them unsaid for the next look and writes "watchdog: flow: pr-watch-dev not reached (<why>)" to
queue.log. A message held for an approval counts as said. Without tables the first line of the day says "Flow: time
limits from PR Watch's next release". The dev session triages (README.md, the flow watch).

## The three systems' daily run

The watchdog starts `run-queue.sh systems-day` once a day (`runner/ts/watchdog.ts`; `state/.watchdog-systems` keeps when)
in tmux `pr-watch-systems`, with the Rust lane's tag in queue.log, and never waits for it: the run on the github.com copy
takes up to an hour when a machine is off (the maintainer, 2026-10-29: "yes to all five and the split": a Rust item ships
on this Mac's cargo, the other systems run once a day on main's head). `runner/ts/systemsday.ts` fetches origin/main and
runs `systemsCheck` on its head when it changed a file under `rust/` since the last daily run (`state/.systems-day` keeps
that head; none yet: every file of `rust/`). A system that fails is one line, "systems <sha7>: fails on windows", which the
dev board turns into one amber notification for each system and sha; one that does not answer is "systems <sha7>: no answer
from linux (log …)" and nothing more. A fix item in the Rust lane (S · bug, titled "windows fails on <sha7>.", queue-add
`--force`) is queued for each red system only when `QUEUE_FIX_ITEMS` in `systemsday.ts` is on; it is off (the maintainer:
"I wanna see as much progress as possible on mac first"). A run that dies keeps no head, so the next day runs it again; a
second run on the same sha asks and queues nothing. A look that throws is one line, "watchdog: systems look failed (<why>)".

## Live at once

The watchdog has no item to finish: when a file of its code changes (runner/ts/, the board's readers) it says so and
starts again in its own tmux pane (`tmux respawn-pane`), and `run-queue.sh restart` restarts it at once, never after the
lanes (one may be stuck), unless its doctor works or `unwatch` turned it off.

## The In flight cards

- The board reads the ship that runs (`node cli.mjs ship <sha>`, its sha and how long) as it reads a release: a ship
  with no line yet shows its own Check running since it started ("scripts being parsed · since 22:08"), never the last
  ship's.
- A stuck stage is amber: "◷ Check  stuck 3 h 52 min  (usually under 1 min) · the watchdog is on it" ("the watchdog is
  not running" when it is not, "the watchdog gave up" once it left it for the maintainer), a line a stage even on a wide
  pane; the card's edge amber. Red stays for a runner that stopped; amber is the watchdog's, never a request to the
  maintainer. A push or release that waits for the other runner's turn, or a session while paused, is not stuck.
- For an hour after the watchdog's "unstuck" line: "✓ Unstuck at 02:31 (Check ran 4 h)" on that runner's card.
