# Order audit (2026-10-27)

Read only. Nothing changed, queued or committed. Skipped what tonight settled: parked items in dev/queue/parked,
WORK.md rules only (workmd-rules-only), one Sonar item per scan, Resume under the top pause, log-says-who.
Sharpest first. Each: what is tangled · example · owner · size · risk.

## 1. One runner has four names
- Tangled: each lane is named four ways, in 8 separate lane lists.
- Example: the feature lane is `app` (queuedir.mjs:39, queuefolder.ts:9), `queue` (state/PAUSED-queue, .done-seen-queue),
  `runner` (sessionlane.ts:10, .watchdog-seen-runner, state/plans/runner-*) and `''` (settingsline.ts:30, settings.ts:13,
  sessions.json). Worse: `pause tests` pauses the tests job (watchlanes.ts:38), but `queuedir done tests` is the tests
  runner's queue (testfix).
- Owner: one lanes table (id, folder, tmux, pause file, log tag), say runner/ts/lanes.ts; every other list imports it.
- Size: M. Risk: a command hits the wrong runner; each new lane adds a 9th list.

## 2. Eleven ways to hold a runner
- Tangled: PAUSED, PAUSED-<lane>, a "pause here" mark, STOP, STOP-<lane>, STOPPED (Stop now/after), .off-<loop>,
  the usage gate, the health check, mac-waits, "features wait for bugs". Two of them both mean "stop after this item":
  `run-queue.sh stop` (STOP files, control.ts:124) and Stop after (STOPPED, stop.ts:54-58, which also touches the STOP files).
- Example: STOP is only the feature runner's file (control.ts:47), yet AGENTS.md:24 tells other agents "build only while
  dev/state/STOP exists". Right now STOP-bugs, PAUSED-queue and PAUSED-testfix exist and no STOP: an agent reads that wrong.
- Owner: control.ts the only writer; one "held because" reader (the board and AGENTS.md read that, never the files).
- Size: L. Risk: an outside agent builds beside a runner, or never builds; a runner looks stopped but is only paused.

## 3. The test rule lives in eight places and they disagree
- Tangled: prompt.md, the .test-later file, run-queue.sh's header, WORK.md, AGENTS.md, three DECISIONS entries, a memory note.
- Example: runner/prompt.md:33 "none for looks. Write no page test", prompt.md:3 "the full suite every 4 items";
  DECISIONS 4525 says each "What you'll see" line has a test; state/.test-later still exists and buildloop.ts:54 reads it as
  "builders write tests and run none"; WORK.md:57 says write each test first and run it.
- Owner: one DECISIONS entry; prompt.md the only build-side copy; .test-later and the header lines go.
- Size: M. Risk: features ship without their tests, or with page tests that are parked.

## 4. List-era code still runs after the move to folders
- Tangled: the runner still reads and writes WORK.md, dev/work.md and dev/tests-work.md as queues.
- Example: shipdocs.ts:131 writes WORK.md's "Next:" line and inbox.ts:118 reads it to decide "the item did not move"
  (a stop); park.ts:88 and parkitem.mjs:16 still park into WORK.md's Waiting; toolsland.ts:13 parks tools items
  under dev/work.md's Waiting; buildworld.mjs:48-52 says the bug list is WORK.md's "Bugs"; groomsort.ts:52 maps
  work.md and tests-work.md. Check workmd-rules-only covers this code, not only the text.
- Owner: queuedir.mjs only. Then queuefile.ts, toolswork.ts, parkitem.*, the migrate step and tests-work.md go.
- Size: L. Risk: a stale line stops a runner; a park lands in a file no one reads.

## 5. "Done" is written three times
- Tangled: done/<lane>/ folder, dev/work.md's Done list (1654 lines), and git log.
- Example: toolsland.ts:7 writes the Done line and then queuedir moves the file to done/tools; AGENTS.md:57 tells hand
  builders to do both; commit b9e10f78a is one such Done-line commit.
- Owner: done/<lane>/ folder. dev/work.md keeps nothing, or goes.
- Size: S. Risk: two records drift; every tools session rereads 1654 lines.

## 6. Too many verbs for one item move
- Tangled: drop, remove, park, cut, parkinbox, replace, unpark, plus `run-queue.sh unpark` (tools/unpark.mjs),
  `queue-remove`, and inbox remove-*.txt.
- Example: drop and park both move the file to parked/ (queuedir.mjs:14,19), drop's commit says "cut:". remove's
  usage says "its text is under Waiting" (queuedir.mjs:332), and Waiting is gone. Two unpark tools (README:854, queuedir.mjs:20).
- Owner: queuedir with four verbs: add, done, park (with why), unpark. Delete only on the maintainer's word.
- Size: M. Risk: wrong verb, item lost or built twice.

## 7. "Pinned" means four things
- Tangled: order.ts:4-27: "Pinned: first" goes on top, "Pinned: after X" follows X, any other "Pinned:" stays where it is,
  "Pinned: last" is the bottom (same as "Placed: last").
- Example: the queue-order note says no pins to the bottom, yet order.ts:27 still reads "Pinned: last". resume-here says
  "Pinned: after" falls back to its own place once X ships.
- Owner: order.ts, two words only: "Pinned: first" and "Placed: last".
- Size: S. Risk: an item sits where nobody expects.

## 8. DECISIONS headings say the old rule
- Tangled: a "Then (date)" changes a rule but the bold heading stays. CLAUDE.md tells sessions to read headings by grep.
- Example: 3251 heading "Builders write the tests and run none", overturned at 4406; 3322 "tests job's bugs come after every
  other bug" is moot by 3288; 3275 points at WORK.md's "Bugs (in order)"; 3445 says items go to dev/queue/archive and
  "a parked item stays under Waiting".
- Owner: DECISIONS. Rule: when a Then lands, rewrite the heading to the rule in force.
- Size: M. Risk: a session follows a dead rule from the heading list.

## 9. Installed skills are stale copies
- Tangled: some installed skills are copies, not links to the repo.
- Example: .claude/skills/progress and ux-check are copies dated Oct 23-24; dev/skills has newer ones (Oct 25), and progress
  differs in its paths. ~/.claude/skills/ticket-workflow and write-ticket differ from skills/ in SKILL.md. devboard is a link.
- Owner: the repo folder; installs are links (setup.sh).
- Size: S. Risk: sessions follow old skill text.

## 10. Numbers copied into prose
- Tangled: a number is in code or state, and again in docs and notes, each different.
- Example: usage gate: WORK.md:24 "usage.py --gate 15", the usage note 21 %, gate.json points 5. Tests runner load:
  run-queue.sh:53 "default 20", sessions.json 200, the load note "deleted", MEMORY.md "load guard 20". Release cut:
  AGENTS.md:61,63 "hourly", "within the hour"; release.ts:13 3 hours.
- Owner: the code or state file. Docs name the file, never the number.
- Size: S. Risk: someone acts on a wrong number.

## 11. Usage text and README describe the old runner
- Tangled: run-queue.sh prints its header (lines 2-24) as usage; it and the 862-line README restate the code, stale.
- Example: run-queue.sh:14 inbox remove-*.txt, :18 park "under Waiting", :43 WORK.md's Bugs list, :50 tests-work.md;
  README:1 still titled "pr-watch-tools"; README:857 "Waiting for the maintainer"; WORK.md:21 ship.py, usage.py (ported).
- Owner: commands.mjs usage text for commands; README keeps the why, not the how.
- Size: M. Risk: hand use follows text the code no longer does.
- Done 2026-10-29: help from the code (`run-queue.sh help`); the header and README keep only the why.

## 12. Memory notes that are stale or repeat DECISIONS
- Tangled: notes kept after the work ended, or copies of rules that moved.
- Example: optimizations-first says keep PAUSED-queue until the plan/build split ships; opus-only is superseded yet in the
  index; test-later-mode's body contradicts its own description; queue-order and tools-queue describe WORK.md and work.md
  lists, groom.py, queue-add.py; usage-conservative's description still says "Opus only".
- Owner: DECISIONS for rules; notes keep only how to work. Mark ended notes, archive on the maintainer's word.
- Size: S-M. Risk: an agent loads a dead rule (AGENTS.md:14 tells outside agents to read them).

## 13. sessions.json has two writers
- Tangled: the board (settingsio.ts:2) and the runner (sources.mjs:15) both write the whole file.
- Example: a source switch and a model change close together: the later write drops the other.
- Owner: one writer, `run-queue.sh settings`; the board calls it.
- Size: S. Risk: a setting silently lost.

## 14. Build rules written in three files
- Tangled: WORK.md "Rules for building", AGENTS.md "How to build" and "Commit", runner/prompt.md.
- Example: "no attribution" is in WORK.md:66, AGENTS.md:52, prompt.md:92 and a memory note. Commit cc3e9caa8 made WORK.md
  the one rules file, but AGENTS.md and prompt.md still carry their own copies.
- Owner: WORK.md; AGENTS.md and prompts point to it, plus what is only theirs.
- Size: M. Risk: one copy changes, the others do not.

## 15. State piles up
- Tangled: about 90 files in dev/state (57 hidden), one copy per lane of each, plus state in dev/usage.
- Example: .watchdog-seen-*, .watchdog-tries-*, .queue-base-*, .shipped-*, .done-seen-* (one each per lane); 157 plan
  files in state/plans, written by plan.ts:14, never removed; dev/usage/usage-cache.json.*.tmp leftovers; dev/old holds 6
  tracked one-off scripts.
- Owner: one state file per lane (or per loop); plan file removed when its item ships.
- Size: M. Risk: hard to tell what holds a runner; more files to read and get wrong.

## Quick wins (S, safe, no decision needed)
- Fix queuedir remove's usage text (queuedir.mjs:16-17, 332): no "Waiting".
- AGENTS.md:24: read STOPPED, not STOP; AGENTS.md:61,63: the cut comes after 3 hours.
- WORK.md:21-26: name the TypeScript tools, drop "--gate 15".
- prompt.md:3: the full suite runs on each release tag, not every 4 items.
- run-queue.sh:14,18,43,50,53: drop the lines about lists, remove-*.txt and Waiting.
- MEMORY.md index: usage and load lines point at gate.json and sessions.json, no numbers.
- Link .claude/skills/progress and ux-check to dev/skills.
- README.md:1 title "dev", not "pr-watch-tools".
