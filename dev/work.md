# Tools queue

The dev tools' own queue (the runner, the dev board, usage): built here, never through PR Watch's queue. Same item
format and order rule as PR Watch's WORK.md: by turns over size, S S S M M L (DECISIONS), in a size bug > behaviour > feature > docs > polish; an item
placed by hand says "Pinned: …" ("Pinned: first" keeps it on top). The runner keeps this list in that order too
(runner/groom.py, at every apply). Board-only items go live at /reload-plugins; items that change run-queue.sh go live
at the runner's next restart (bash reads a script as it runs it). Whoever builds an item says each stage as it begins,
for the dev board's Dev tools fold (its In flight): `runner/tools-flight.py build --item "<title start>" --branch <branch>`, then
`check`, `merge --note "<what it waits for>"`, `live`, `done`.

## Queue (in order)

1. **A doctor's fix for a failed release ships before the release is cut again** *(S · bug)*
   
   `release()` in runner/ts/watchdog.ts ignores `cure.sha` (only `down()` and the stage path read it). So when a release doctor fixes the cause and ends READY with a commit, the watchdog cuts main again without that commit, the cut fails the same way, and another doctor is needed. Seen twice on 2026-10-22 (state/queue.log):
   - 16:05-16:26: v1.237.4 failed at the README pictures; its doctor ended READY ba70f0e; the new cut, v1.238.0, failed the same way; a second doctor pushed ba70f0e by hand.
   - 21:18-21:58: v1.242.0 failed five times (21:18, 21:24, 21:38, 21:44, 21:50) on the same phone README picture; the 21:33 doctor's fix (69faa916) never reached main; the 21:58 doctor shipped it as 63a7fc4 by hand. The bug and tests runners were left for the maintainer (the 4th in 12 h).
   When a release doctor names a commit, push and release it (run-queue.sh push <sha>) before any new cut, and say so in queue.log ("release vX: the doctor's <sha> pushed, cut again").
   Pinned: first (the maintainer, 2026-10-22)
   Queued: 2026-10-22 17:52
2. **TypeScript: no new Python lands in dev/: a check lets the count of .py files only go down, a build that changes a small one ports it, and new tools items name TypeScript.** *(S · behaviour)*
   The maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", then "how about the boyscout rule, why don't the new queue items implement in the new language from the beginning?". DECISIONS "The dev side is TypeScript; PR Watch stays Python. New dev work is TypeScript from the start." (63f4a1cf). Why: the port stopped halfway and new Python kept landing beside its twins (groom.py and order.ts, queuedir.py and queuedir.ts); every change paid twice. Plan and inventory: dev/specs/ts-migration.md.
   Expected:
   - The list, one file: dev/python-left.txt, one line per .py under dev/ that git sees (git ls-files --cached --others --exclude-standard; dev/mockups/ is ignored): "<path> · keep: <why>" for the 9 exceptions of dev/specs/ts-migration.md, "<path> · port: <the port item's title start>" for the rest.
   - The ratchet, in the tools runner's check: a new part "python" of devboard/check.sh, run with the others (node runner/ts/cli.mjs pyleft; runner/ts/pyleft.ts). It fails, naming the file: (a) a .py under dev/ not on the list: "new Python in dev/: <path>: write it in TypeScript (DECISIONS: the dev side is TypeScript)"; (b) a listed file that is gone: "<path> is gone: take its line out of dev/python-left.txt"; (c) the list longer than origin/main's copy (git show origin/main:dev/python-left.txt): "dev/python-left.txt grew: <the new lines>". So the count only goes down, and a new exception needs a hand edit on main.
   - The boy-scout port, one line each in runner/prompt-tools.md, prompt-plan.md and the tools fix and doctor prompts (runner/ts/fix.ts, doctor.ts): a build that changes a .py under dev/ ports that file to TypeScript in the same build and deletes it when it is under 200 lines; a bigger one gets its port queued as the next tools item (queue-add, Pinned right after the item being built), unless a "TypeScript: <file>" item is already queued. Never skipped. prompt-tools.md's test line (step 2: "devboard/tests/test_*.py for the Python and bash parts") becomes node tests for every part.
   - New dev work is TypeScript: prompt-tools.md, prompt-plan.md and the groom prompt (runner/ts/groom.ts) say a tools item names TypeScript modules, never "extend <x>.py" or a new .py. A plain check before the groom session (pyleft.ts pyNamed): each queued tools item that names a .py under dev/ (not a "keep" one) and whose title does not start "TypeScript:" is listed in the groom session's prompt, which rewrites it to name the TypeScript module (an edit of its item; the port item first when the file is 200 lines or more). Not an ask for the maintainer. The first groom after this ships finds about 15 (Queue 2, 6, 10 to 16, 20 to 23, 26, 27, by work.md's numbers of 2026-10-22).
   - Deleted, no backup (git keeps them; the maintainer, 2026-10-22: yes): dev/old/findings-to-channel.py (a stopgap until "Send to channel", shipped) and dev/examples/example_body.py (one hand-made example); nothing calls either. They get no line in dev/python-left.txt.
   - DECISIONS "The dev side is TypeScript; PR Watch stays Python…" (63f4a1cf) gets one Then line: the ratchet (dev/python-left.txt, the count only goes down) and the 200-line bar of the boy-scout port, with the maintainer's words above.
   Tests, first, each seen failing: runner/ts/tests/pyleft.test.mjs on a temp git repo: a new dev/x.py fails naming it; a listed file deleted fails naming its line; a list one line longer than origin/main's fails; a list one line shorter passes; a file under an ignored folder is not counted. runner/ts/tests/prompts.test.mjs: prompt-tools.md, prompt-plan.md, fix.ts's and doctor.ts's prompt carry the boy-scout line; groom.ts's prompt carries the TypeScript-items line. runner/ts/tests/groom.test.mjs: an item naming runner/settings.py to extend is listed for the groom session; a "TypeScript:" item and an item naming a keep file are not.
   Files: dev/python-left.txt (new), dev/old/findings-to-channel.py and dev/examples/example_body.py (deleted), runner/ts/pyleft.ts (new), runner/ts/parts.mjs, devboard/check.sh, runner/prompt-tools.md, runner/prompt-plan.md, runner/ts/fix.ts, doctor.ts, groom.ts, groomworld.mjs, the tests above, DECISIONS.md, dev/README.md (check.sh's parts, the list).
   Fits with: every "TypeScript: …" item after it takes its files' lines out of the list. The ux-check item ports its scripts/measure.py to TypeScript as it copies the skill into dev/skills/ (the maintainer, 2026-10-22: yes).
   Pinned: right after "A doctor's fix for a failed release ships before the release is cut again" (the maintainer, 2026-10-22: "let's finish the migrations"; the doctor fix stays first; before the queue folder's part 3, so part 3 touches one place)
   Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
   Queued: 2026-10-22 23:24
3. **TypeScript: groom.py goes; the queue's order, its turns and the grooming record are one TypeScript module.** *(M · feature)*
   DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 2. Today the order lives twice: runner/groom.py and devboard/hooks/reader/order.ts (kept equal by test_order_parity.py); 15 calls from the runner and run-queue.sh.
   Port: groom.py's order, place and groomed onto reader/order.ts (it is the order already); its turn, turns, begin, drop, ask, note, summary and find into runner/ts/groom.ts (or a new runner/ts/groomrecord.ts if groom.ts passes 300 lines), with records.py's saved-in-one-step write and gitstamp.py's Queued-from-git; sort only while a list still exists (part 4 of the queue folder deletes it). Callers switch to the module or to node cli.mjs groom <command>: tools-runner.sh, toolsworld.mjs, toolsloop.ts, inbox.ts, buildloop.ts, groomworld.mjs, buildworld.mjs, queuemodel.ts, reader/queuefolder.ts, reader/asks.ts, run-queue.sh. state/groom.json and state/queue-turns.json keep their shape.
   The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs the script by path (a hook, a skill, a build prompt) calls `run-queue.sh <part>` or `node runner/ts/cli.mjs <part>` (runner/ts/parts.mjs). Nothing on screen changes.
   Tests: devboard/tests/test_groom.py (574 lines) and test_groomday.py to runner/ts/tests/groom.test.mjs and groomday.test.mjs, same cases; test_order_parity.py goes (one code, nothing to compare).
   Files: runner/groom.py, records.py, gitstamp.py (deleted), runner/ts/groom.ts, groomworld.mjs, the callers above, devboard/hooks/reader/order.ts, dev/python-left.txt, dev/README.md (groom.py's lines).
   Fits with: "The queue is a folder of item files", parts 3 and 4, then build on this module. Queue items "A pin can name an item whose title…" and "An item the maintainer sends to the bottom is Placed: last" then change order.ts, not groom.py.
   Pinned: right after "TypeScript: no new Python lands in dev/"
   Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
   Queued: 2026-10-22 23:24
4. **TypeScript: queuedir.py and queue-migrate.py go; the queue folder's commits and the move of the lists into files are TypeScript.** *(M · feature)*
   DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 3. Part 2 of the queue folder (2026-10-22) added runner/queuedir.py (280 lines) beside runner/ts/queuedir.ts (the pick), and queue-migrate.py (123) for the tools lane; part 3 needs both for the app, bugs and tests lanes.
   Port: queuedir.py's ensure, sync, done, remove, replace (the queue branch's worktree, its lock, 3 push tries, the queue.log lines) into runner/ts/queuedir.ts beside firstOf (a world file for git if it passes 300 lines); queue-migrate.py into runner/ts/queuemigrate.ts, same counts, same refusal on a mismatch, same marker. Callers: toolsloop.ts, toolsworld.mjs, toolsland.ts, setup.sh, run-queue.sh (node cli.mjs queuedir <command>).
   The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs the script by path (a hook, a skill, a build prompt) calls `run-queue.sh <part>` or `node runner/ts/cli.mjs <part>` (runner/ts/parts.mjs). Nothing on screen changes.
   Tests: devboard/tests/test_queuedir.py, test_queuemigrate.py and queuekit.py to runner/ts/tests/queuedir.test.mjs and queuemigrate.test.mjs, same cases.
   Files: runner/queuedir.py, queue-migrate.py (deleted), runner/ts/queuedir.ts, queuemigrate.ts (new), toolsloop.ts, toolsworld.mjs, toolsland.ts, setup.sh, run-queue.sh, dev/python-left.txt, dev/README.md.
   Fits with: "The queue is a folder of item files", part 3, extends these modules for the other lanes instead of the Python.
   Pinned: right after "TypeScript: groom.py goes"
   Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
   Queued: 2026-10-22 23:24
5. **TypeScript: queue-add.py and tools-work.py go; adding an item and the tools runner's work.md changes are TypeScript.** *(M · feature)*
   DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 4. queue-add.py (190 lines) is run from 13 places (inbox.ts, doctor.ts, world.mjs, docsweep.ts, errorsloop.ts, bugitems.ts, groom.ts, reader/testsjob.ts, run-queue.sh) and by hand by every session that queues.
   Port: queue-add.py into runner/ts/queueadd.ts: its refusals (unreadable, unconfirmed, no tag, a wrong lane naming the valid ones), the flaky park, the error record line, the place line with its neighbours, --dry-run, --force, --lane; with stringscrub.py's scrub and queuefile.py's unreadable, unconfirmed and lane_of (reader/items.ts has inboxItem). tools-work.py's commands into runner/ts/toolswork.ts. Sessions and prompts call "run-queue.sh queue-add <name> <item file> [--lane …]"; every mention of queue-add.py in the prompts, skills, memory notes and README.md follows.
   The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
   Tests: devboard/tests/test_queueadd_lane.py, test_queueadd_record.py, test_queueadd_scrub.py, lanekit.py and test_toolsrunner.py's tools-work cases to runner/ts/tests/queueadd.test.mjs and toolswork.test.mjs, same cases.
   Files: runner/queue-add.py, stringscrub.py, tools-work.py (deleted), runner/ts/queueadd.ts, toolswork.ts (new), the callers above, runner/prompt*.md, runner/charter.md, dev/memory (queue-order, check-queue-before-queuing, tools-queue), dev/README.md, dev/python-left.txt.
   Fits with: "The queue is a folder of item files", part 3 (the other lanes' adding) builds on queueadd.ts; part 4 deletes inbox-apply.py, queuefile.py, queue-insert.py, queue-remove.py, workmd-merge.py and queue-order.py as it plans: none of them is ported.
   Pinned: right after "TypeScript: queuedir.py and queue-migrate.py go"
   Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
   Queued: 2026-10-22 23:24
6. **A build that changes a screen runs ux-check's States and Words steps before it ships.** *(S · behaviour)*
   Pinned: right after "TypeScript: queue-add.py and tools-work.py go" (the maintainer, 2026-10-22: yes to moving it up; after the doctor fix and the four TypeScript queue items).
   The maintainer, 2026-10-22: yes. Why: three confusing rows shipped that day: "AC 9 partly · you" on a criterion whose fix was pushed; "Waits for <the maintainer>" three times with no action; "Its session ended" in amber with Resume on a finished ticket. A States + Words check catches each. Today only the dev chat and mockup agents run ux-check; no runner prompt names it.
   Where: (1) Track the skill: the main checkout's `.claude/skills/ux-check` (SKILL.md, references/, scripts/measure.py; git-ignored there) becomes `dev/skills/ux-check/`, copied as it is (dev/ never ships), but for scripts/measure.py (229 lines): it is ported to TypeScript, scripts/measure.mjs run by node (the same arguments, output and --self-test; its headless Chrome the same $CHROME), and SKILL.md names measure.mjs. No .py is copied into dev/ (DECISIONS "The dev side is TypeScript…", 63f4a1cf; the maintainer, 2026-10-22: yes to porting it). The main checkout's copy follows through the link. dev/setup.sh board() links `.claude/skills/ux-check` to it, as it links devboard; a real folder there whose files match is swapped for the link, else it is left and said. (2) runner/prompt.md, a new last paragraph of step 3: an item is visible when its text names a docs page, a TOUR stop or a mockup, or its diff touches dashboard/ or app/PanelOpen.swift. A visible build reads `{TOOLS}/skills/ux-check/SKILL.md` and `references/states-and-words.md` and runs only steps 4 (States) and 5 (Words) on the changed screen, not the full method. A finding that breaks a law, or words that hand the user a puzzle, is fixed in the same build; one that needs the maintainer's choice goes the step 8 way (WAITING, the question under "Waiting for the maintainer"). The verdict table goes in the last answer, above the READY line. (3) dev/README.md: one line under runner/ for the tracked skill.
   Cost: visible builds only, about 3-5 extra minutes and about 5-10 % more of that build's usage; other builds unchanged.
   Test: devboard/tests/test_promptskills.py: prompt.md names `{TOOLS}/skills/ux-check/SKILL.md` with "States" and "Words", and that path is a tracked file under dev/ (fails today: no such line, the skill is untracked); measure.mjs --self-test passes as measure.py's does, as a node test (runner/ts/tests/), and no .py is under dev/skills/.
   Confirmed: the maintainer, 2026-10-22: yes to running ux-check's States and Words steps in builds of visible items.
   Queued: 2026-10-22 23:24
7. **ship.py takes "No visible change" like "Nothing visible yet": an item that names a mockup only as the picture it serves needs no side-by-side picture.** *(S · bug)*
   Why: 2026-10-22 the build "A PR's states are kept at each check, with each one's last 20 moves, for the state map." (M · behaviour) says "No visible change" and names dev/mockups/statemap/statemap.png as the map it serves. ship.py refused it: lookcheck.py's SHOWS_NOTHING only knows "Nothing visible yet". The build changed the item's words to pass.
   What you'll see: an item that says "No visible change" ships without a tests/looks/ picture, as one that says "Nothing visible yet" does.
   Expected: runner/lookcheck.py SHOWS_NOTHING also matches `no visible change` (case-insensitive); its docstring and ship.py's line 10 name both.
   Tests (first, seen failing): lookcheck refusal() with an item text holding "No visible change" and a mockups/ path and no picture gives None; the same text without the phrase still gives the refusal.
   Files: runner/lookcheck.py, runner/ship.py, its test.
   Queued: 2026-10-22 10:35

8. **A build that changed nothing to ship says "nothing to release" on its In flight card: no release time, the Release stage drawn done.** *(S · bug)*
   Why: 2026-10-22 ~02:28 the build "Settings has a Usage tab…" found the feature already shipped in v1.217.0 and only dropped its queue entry (21618d0 "Settings has a Usage tab: already shipped in v1.217.0, its queue entry dropped", WORK.md only). The release step logged "nothing to release". The card still said "release ~02:34" in its header, "– · with the next release" on the Release row, and drew the bar's last segment grey (waiting). The maintainer could not tell what was happening: it read as if a release was still coming.
   What you'll see: such a build's Release row says "nothing to release · already shipped in v1.217.0" (the version when the commit names one; else just "nothing to release"), the header has no "release ~HH:MM", and the bar's Release segment is drawn done, not waiting grey. A build whose code truly ships with the next release (app files changed, no Unreleased section in CHANGELOG.md) keeps "with the next release" and its time.
   Expected:
   - reader/shipping.ts (line ~106, `nothing to release` → release 'waits', later true): when the pushed commit changes only WORK.md (`git show --name-only` of the commit; the queue's own file, nothing the app ships), set release 'done' and a new `nothing: true` (model.ts Ship type), and `shipped_in` from the commit subject's "already shipped in (v\d+\.\d+\.\d+)" when there. Any other changed file keeps release 'waits', later true, as today.
   - reader/flight.ts (line ~100): the Release stage for `nothing` is state 'done', value '–', detail "nothing to release · already shipped in vX" or "nothing to release"; no release_eta (the header in Flight.tsx:77, status.ts:25 and running.ts:28 then drop it by themselves).
   Tests (first, seen failing), in devboard/tests/reader-flight.test.ts: (1) a commit changing only WORK.md with subject "…: already shipped in v1.217.0, its queue entry dropped" then "nothing to release": release 'done', detail "nothing to release · already shipped in v1.217.0", release_eta ''; (2) the same with no version in the subject: detail "nothing to release"; (3) a commit changing app files then "nothing to release": release 'waits', detail "with the next release", an eta (the existing test's case kept).
   Docs: dev/README.md where the In flight card's Release stage is described, one line; no tour stop (the dev tools, not the app).
   Files: devboard/hooks/reader/shipping.ts, devboard/hooks/reader/flight.ts, devboard/hooks/model.ts, devboard/tests/reader-flight.test.ts, dev/README.md.
   Fits with: "A tests runner works the failing tests from its own queue…" adds a Tests lane drawn by the same flight reader; this fix covers every lane, whichever builds second keeps both.
   Confirmed: the maintainer, 2026-10-22: "yes queue it".
   Queued: 2026-10-22 10:35

9. **The flow watch expects a ticket's next step only at the merge of its last open PR, counts one that came just before the merge line, and takes any of several states.** *(M · bug)*
   Found 2026-10-22, three false alarms. state-machine.log, UTC:
   - "API-1 pr Merged 16:36, no step Finishing after 10 min" and "no jira Merge after 10 min", yet both had happened: 13:33:59 "jira API-1: none → story by check · Its PR merged: Moved to Ready to Test"; 13:34:00 "step API-1: pr → finishing by check"; 13:34:59 "finishing → done by session"; 13:36:51 "would refuse pr team-repo#120: Fixing → Merged by check · … · API-1". The ticket check saw the merge (13:33:44 on GitHub) three minutes before the My PRs check logged it.
   - "API-2 pr Merged 18:56, no step Finishing after 10 min" and "ops-repo#158 pr Merged 18:56, no jira Merge after 10 min": 15:56:46 "would refuse pr ops-repo#158: Waits for GitHub → Merged by check · merged by … · API-2". API-2's other PR, team-repo#118, is still open (kept in Waits for GitHub, ticket API-2, in myprs/states.json), so Finishing and the Jira move rightly wait for it.
   Why 1: missed() in dev/runner/ts/flow.ts:111-116 looks only at moves logged after the Merged line (`moves.slice(i + 1)`), so a step logged first never counts.
   Why 2: the PR table expects ("jira", "merge", 10) (bin/tickets/prstates.py:60), but a ticket with no story above it moves at the "story" point (bin/tickets/movepoints.py:53), and an "Ask me" row goes to "asked". One expected state cannot say that.
   Why 3: flow.ts has no rule for a ticket with several PRs: every Merged move expects Finishing. The log cannot tell it: only the Merged line names the ticket (prkeep._ticketed, bin/tickets/prkeep.py:48-50), so a still-open PR of the same ticket is unknown to the watch.
   Expected:
   - App: prkeep.merged() (bin/tickets/prkeep.py:107) adds the ticket's other kept PRs not Merged or Closed (same "ticket" in myprs/states.json) to the why: "merged by X · API-2 · waits for team-repo#118".
   - flow.ts missed(): a move whose why says "waits for <key>" expects nothing; the merge of the last PR carries the expects.
   - A move counts as the expected one when it came after the key's previous kept move, not only after the expecting move.
   - An expected state may be several, "merge|story|asked" (contract in dev/specs/watchdog.md, its Missed line, which also gets the "waits for" rule); flow.ts takes any of them, and the line names the first.
   - prstates.py:60 prints ("jira", "merge|story|asked", 10); tests/test_statesctl.py:49 and :62 follow. The app part ships first, or the watch keeps reading "merge" and expecting at every merge as today.
   Tests first, each seen failing. dev/runner/ts/tests/flow.test.mjs (samples in flowkit.mjs): the API-1 lines above give no missed signal; a jira move to "story" meets "merge|story|asked"; a Merged line "· API-2 · waits for team-repo#118" with no step after 10 min gives no missed signal, and the later Merged line of team-repo#118 naming API-2 with no step after 10 min gives one. bin/tickets/tests/test_prkeep.py: two kept PRs of one ticket, one merged, its line ends "· waits for <the other>"; the last one merged has no "waits for".
   Queued: 2026-10-22 19:42

10. **Every cut line on the dev board shows its whole text on hover, as a queue item does; Notifications cut too.** *(M · behaviour)*
    The maintainer, 2026-10-20, with five screenshots: "hovering here doesn't show full text" on the Queue's building row, In flight's title (both lanes), Released's lines and Errors' lines with their "→ bug queued:" lines; then "I think notifications should use the same hover behavior instead of showing full text always". Today only a queue's item rows do it (devboard/hooks/queuehit.tsx, { hoverAt: <title> }, view.hovers; the maintainer, 2026-10-19: "I want to see the full text on hover for an item in the queue").
    Expected: one shared hover, not a copy per card: any line the board cuts with … is drawn whole under the pointer, one row per line it takes, kept while the pointer is on any of them, as the queue's item rows do today. That covers the Queue's building row, In flight's title, Released's lines, Errors' lines and their bug lines, and Notifications, which now cut each line to one row like the others and show the whole text on hover. Lines that fit stay as they are.
    Tests: each of those cards draws a cut line whole while the pointer is on it and cut again when it leaves; Notifications draws a long line cut with …; a queue item still works as before. Files stay ≤300 lines (memory clean-code-owner).
    Confirmed: the maintainer's words above.
    Queued: 2026-10-21 00:51

11. **The Usage card shows who used what in one table, today (since 07:00), a day and this week, with what the week allows a day, and each choice ends in one verdict line.** *(L · feature)*
    The maintainer, 2026-10-21, on the Usage card: "it's just confusing, I want to know the build, my sessions, and pr watch and their rate of usage a day, and this week". Today "your sessions 9 % · PR Watch 10 % · together 11 % a day" mixes week totals with a rate per day, shows only in the builds' own line choices, and each choice words its state differently ("their line now", "their share by now", "builds' line … now").
    What you'll see (mockup dev/mockups/usage-modes/usage-modes.png, panels 1-6, 9 and 10): under the week chart, in every choice, a table: rows builds, your sessions, PR Watch, all; columns "today (since 07:00)", "a day" (the average since the reset, counting at least one whole day) and "this week". Under it "left 60.0 % for 4.5 days: the week allows 13.3 % a day" (what is left over the days left), the red "runs out about … at this week's 16.0 % a day" line when it does, and "only builds ever wait; your sessions and PR Watch never do", said once. Then "┇ Builds may use [choice ▾]", the choice's verdict first, "builds go · 2.6 of 5.0 % today (since 07:00) · 10 % by Thu 07:00" (green) or "builds wait until about Thu 02:10 · …" (red), in the same "X of Y %" words in every choice, then its boxes; the curve's non-% boxes fold under "› curve shape"; "no limit from Sun 19:00, the week's last 12 h" is its own grey line, only where that rule holds. The folded card's title line adds "· builds go" or "· builds wait". The week chart's area under all use is three stacked bands, bottom to top builds, PR Watch, your sessions, in the dataviz skill's first three colours (builds a deeper blue, PR Watch aqua, your sessions orange; the light themes' steps of the same hues), a thin surface gap between bands; the calendar, the builds' line and the runs-out projection sit over them on a surface ring. Hovering the chart shows a crosshair, dims the other bands and a box with that moment's % for each ("Tue 15:00 · ▌ PR Watch 8.9 %", then builds, your sessions and all); a legend line under the chart names the three with this week's %: "▌ builds 9.5 %  ▌ PR Watch 16.0 %  ▌ your sessions 14.5 %  this week". The table's row marks use the same colours.
    Rules: "today" starts at the reset's hour (07:00 here), the same day the rate already uses, labelled "today (since 07:00)" everywhere; after a refill the "this week" and "a day" columns count from the refill and the head says so; with an estimated read the all row carries ≈ and your sessions take the rounding, so the rows add up to all.
    Tests: the table's numbers from a made-up series (Wed 19:00: 2.6/3.8/9.5 builds); "a day" right after the reset divides by one day, not two hours; the allows line; each choice's verdict, go and wait; no "no limit from" line under auto's curve; every line within 80 columns and the narrowest card. The three bands add up to all at every point; the hover box at Tue 15:00 gives each one's % then; the legend gives this week's.
    Docs and tour: dev/README.md "Builds may use" paragraph, dev/specs/board-ghostty.md "Builds may use"; no tour stop (the board's own tools).
    Files: devboard/hooks/components/Usage.tsx, components/BuildsMay.tsx, components/Budget.tsx (shareParts, outParts go into the table), a new components/UsageTable.tsx, gate.ts (one verdict), devboard/tests, WeekChart.tsx and weekchart.ts (the bands, the hover), palette.ts (the three colours per theme).
    Needs first: "usage.py's series gives PR Watch's use and your sessions' as a course over the week".
    Confirmed: the maintainer, 2026-10-21: "today" since 07:00, "the week allows" = what is left over the days left. Then, to frames 9-10 (the bands, the dataviz colours): "all looks good".
    Queued: 2026-10-21 00:51

12. **An In flight card sees its runner's plan session: the item, its Build stage running with "planning", and the minutes in.** *(S · bug)*
    Why: 2026-10-22 02:33-03:47 the bug runner's plan session for "test_pages fails on v1.203.2: 6 tests." ran (queue.log "[bugs] start: …", "[bugs] session on the API credit (plan)", its live file sessions/20261022-023320-plan.txt.live, tmux pr-watch-bugs working), yet BUGS IN FLIGHT said "running · Nothing builds or ships now". Cause: devboard/hooks/reader/building.ts building() counts only a session labelled "build" (live.py <answer> build) or the old "You are a fresh pr-watch" prompt; a plan session is labelled "plan" (runner/ts/plan.ts, session.ts stageOf). So bugRunner() finds no build, its state stays "running", and flight() draws nothing. The feature lane has the same gap (02:59-03:04, its plan for the Map link item). Missed when "Each runner plans on Opus and builds on Sonnet…" shipped (647a17d): only Watch names the stage.
    Expected:
    - building() takes a runner session labelled "plan" as well as "build", the same item from the last "start: " line, and says which (a field stage: 'plan' | 'build').
    - flight.ts building(): for a plan, the Build stage runs with its minutes, unit "min", detail "planning · since HH:MM" (no expected time: a plan's length is not a build's); the other stages wait as now. No new stage, no new look.
    - bugRunner() state "building" during a plan, so the card's edge pulses and no "Nothing builds or ships now".
    - The tools lane is not touched (its flight comes from tools-flight.json).
    Tests (first, seen failing), devboard/tests/reader-flight.test.ts: a bug lane with a "[bugs] start: X" line and a live "plan" session: bugs.flight.item is X, the Build stage is running with "planning" and its minutes, bugs.runner.state is "building"; the same for the feature lane; a "build" session still reads as today.
    Docs: dev/README.md, one line where the In flight card's Build stage is described; no tour stop (the dev tools).
    Files: devboard/hooks/reader/building.ts, devboard/hooks/reader/flight.ts, devboard/hooks/model.ts (Building.stage), devboard/tests/reader-flight.test.ts, dev/README.md.
    Fits with: "A build that changed nothing to ship says "nothing to release"…" (inbox/tools) edits flight.ts's Release stage, other lines. "A tests runner works the failing tests from its own queue…" (tools Queue 1) adds a lane drawn by the same reader: it gets this for free.
    Queued: 2026-10-22 10:35

13. **A restart starts its wait again on the new files, and the tests runner is never held by the load (the load guard deleted).** *(S · bug)*
    Why: 2026-10-22 the tests runner stopped at 12:56 and never started again. The restart of 12:33 reused the wait started at 11:49 (tmux pr-watch-restart), which ran the 11:49 files: their RUNNERS had no tests runner, so it dropped the mark and never started it. And the maintainer: "I don't like that load is stopping the tests queue, now tests queue is useless, doing nothing".
    Expected: built and checked already, on branch restart-own-stop (2 commits: 4b6511d5 restart.ts kills a running wait and starts a new one; ed9626f0 buildloop.ts no longer calls loadWait, README and memory/machine-load-limits.md say so). Land them: rebase onto main, `node --test runner/ts/tests/*.test.mjs`, devboard/check.sh, fast-forward main. Skip it if main has both commits already.
    Then delete outright, no backup (the maintainer, 2026-10-22: yes): runner/ts/loadwait.ts and runner/ts/tests/loadwait.test.mjs; the testfix.load setting (runner/settings.py --load, LOAD and its docs lines, its tests in devboard/tests/test_settings.py, the `load` field in devboard/hooks/model.ts, the "testfix.load" key in state/sessions.json, set to 200 by hand as a stopgap); the board's "Waiting: load · starts under 20" line (devboard/hooks/lanes-tests.ts WAITING and its tests in devboard/tests/reader-testfix.test.ts, testslane.test.ts, fixtures.ts); README.md's sentence on the old guard. devboard/check.sh green after.
    Tests: in the commits (control.test.mjs "a restart while an earlier restart still waits...", buildloop.test.mjs "the tests runner starts its item at once...").
    Files: runner/ts/restart.ts, runner/ts/buildloop.ts, runner/ts/buildworld.mjs, runner/ts/loadwait.ts, runner/settings.py, devboard/hooks/lanes-tests.ts, devboard/hooks/model.ts, their tests, README.md, memory/machine-load-limits.md, state/sessions.json.
    Queued: 2026-10-22 14:51
14. **The personal copy's release copy goes past a failed release, ends with the newest marked Latest, and never runs twice at once.** *(S · bug)*
    Seen 2026-10-22: st4s1k/pr-watch had releases only up to v1.192.6 (Latest), 142 behind v1.235.2. Cause: since 33125ec2 (2026-10-19 16:03) bin/release.sh runs only `git config prwatch.afterRelease`, which stayed unset on this Mac until the maintainer ran `dev/setup.sh` on 2026-10-22 12:08; releases said nothing in between. That run's catch-up copies them; Latest stays v1.192.6 until the very last one lands.
    Three gaps in dev/release-mirror.sh that bring the same lag back:
    1. One failed `gh release create` (an upload cut, a timeout, GitHub not reachable) exits 1 at once: every newer release stays uncopied and Latest stays old until the next release runs it again.
    2. Latest is only a flag on the newest's create: if that create fails, nothing marks it Latest.
    3. A release made during a catch-up runs a second copy beside it: both create the same release, the slower one fails "already exists" and exits 1, and the older run can mark an older release Latest after the newer one.
    Fix, dev/release-mirror.sh only: a lock, a folder `$(git rev-parse --git-common-dir)/release-mirror.lock` holding the pid, removed in the EXIT trap; held by a live pid: print "personal copy: another copy runs" and exit 0; a dead pid's lock is taken over. Each create uses --latest=false; a failed one prints "personal copy: vX not copied" and the loop goes on. After the loop, read the missing list again and copy those too (at most 3 passes), so a release made during the run is not left out. Then `gh release edit <newest> -R <to> --latest` when the newest is on the personal copy. Exit 1 when any failed, the last line naming how many.
    Tests first, each seen failing (new dev/devboard/tests/test_release_mirror.py, fake gh first on PATH logging its calls, like test_setup.py's): three missing, the second's create fails: the first and third are copied, the output names the second, exit 1, the last call marks the third Latest; a lock held by a live pid: exit 0, "another copy runs", no create; a dead pid's lock: taken over and copied; a release that appears on the company side after the first pass: copied in the second pass and marked Latest.
    Docs: none (dev tool). Tour: no stop changes.
    Queued by the dev session, 2026-10-22, after the maintainer asked why the personal releases were behind.
    Queued: 2026-10-22 14:51

15. **A queued item that already shipped is dropped by a plain check at every pass, no session: its title against CHANGELOG.md's headings and main's commit subjects.** *(M · behaviour)*
    Why: on 2026-10-22 the app queue still held "Settings has a Usage tab: your plan's numbers, PR Watch's own share by kind, and how much of each 5-hour window and of the week PR Watch may use." though it shipped in v1.217.0: CHANGELOG.md heading "### Settings has a Usage tab: your plan's numbers and PR Watch's share by kind", commits a6a0844f (part 1), 9e4467e7 (2a), b8e4bb10 (2b), c1459661 and 7f129c9c (2c), bbc98f3a "… the Usage tab item is done (shipped in v1.217.0)". The groom sessions (runner/ts/groom.ts groomPrompt) ran many times and never dropped it: they run only after an add, look hardest at the new items, and the "part 1" commit made it look half done. A feature build then spent a whole session finding it shipped (21618d05).
    What you'll see: an item already shipped leaves the queue at the runner's next pass, and the board's Groom row says "dropped: <title> (shipped in v1.217.0, a6a0844f)". One that only looks shipped stays and shows as a groom question: "Drop "<title>"? Looks like <heading or commit>." No Claude session is spent on either.
    Expected:
    - A new script, runner/shipcheck.py <queues|tools> (groom.py is at 351 lines; it imports groom.py's find, drop, note). No AI, no network beyond what git already has: it reads origin/main only (the fetch the pass did).
    - The items: queues = PR Watch's WORK.md Queue, Bugs and Waiting for the maintainer, plus pending inbox items (inbox/*.item, inbox/bugs/*.item); tools = dev/work.md's Queue plus inbox/tools/*.item. A pending inbox item that matches is not dropped: it is asked about (it may be a fresh re-queue).
    - The sources: queues: CHANGELOG.md's "### " headings (with the "## vX" release above each) and the subjects of `git log --format='%h %s' origin/main`. Tools: dev/work.md's "## Done" bold titles and the "work.md: <title> done (<sha>)" subjects. Never a source: subjects starting "WORK.md:" or "work.md: queued", "groomed", "Merge ", "Revert " (a reverted subject does not count either). The 229f2d07 "WORK.md: queued … Settings has a Usage tab …" commit must not match.
    - Words: lowercase, punctuation and the final period out, the item's tag out; the head is the title up to its first ":"; "most words" = at least 60 % of the shorter text's words (small words like the, a, of, and out) are in the other.
    - Clear match, dropped (groom.py drop <list> "<title>" "shipped in vX (<sha>)" or "done (<sha>)"): the same title; or the same head plus most words; or a subject "<head>: already shipped …" or "… item is done (shipped in vX)" naming it. A head that two or more queued items share ("Move-out:", "Docs sweep:") needs most words, never the head alone.
    - Near match, asked (groom.py ask <list> "<title>" "looks like <heading or subject> (<sha or vX>)"): the same head with fewer words; most words without the same head; any match older than the item's own "Queued:" line (it may be a re-queue of something that came back).
    - Parts: subjects "<head>, part N[a-z]: …" count for the item by its head. When the item names parts ("Part N", "Built in N parts") and one named part has no such commit, the item stays, even with a clear match: asked, unless its own "Part N built" lines already record every part with a commit (normal progress, no ask). Every named part with a commit, plus a clear match: dropped.
    - Said once: a drop or ask already in state/groom.json for that title is not written again (groom.py removal() already keeps one remove file per title); groom.py begin keeps the shipcheck's own asks (marked "by": "check") so a groom session does not wipe them.
    - Wired twice: at each inbox apply (runner/ts/inbox.ts applyInbox, after sortList: a new InboxWorld method shipCheck() in buildworld.mjs (queues) and toolsworld.mjs (tools)), so every pass checks every item, not only after an add; and in groomOn (groom.ts) right after w.begin(), before the session, so the session's summary counts them. groomPrompt then says the check's drops and asks are done, and skips them. queue.log: "shipcheck: N dropped · M asked", nothing when both are 0.
    Tests (first, seen failing): devboard/tests/test_shipcheck.py on a temp repo (a WORK.md, a CHANGELOG.md, commits): (1) the real case: the Usage tab item with its Part 1/Part 2 and 2a/2b built lines, the v1.217.0 heading, the part 1, 2a, 2b, 2c and "item is done" commits and the "WORK.md: queued …" commit: dropped, why names v1.217.0 and a sha; (2) a near match: "Settings has a GitHub tab: the host and your login" against a heading "### Settings has a GitHub tab with a token check": asked, not dropped; (3) part 1 of 3: an item naming Part 1, 2, 3, one "<head>, part 1: …" commit and its release heading: stays; asked, but not when its text says "Part 1 built"; (4) two "Move-out:" items and a "Move-out: the threads, part 1" commit: only the one with most words matches; (5) the same run twice writes one remove file and one ask. runner/ts/tests/groom.test.mjs: groomOn calls shipCheck after begin and before the session; runner/ts/tests/inbox.test.mjs: applyInbox calls it after sortList.
    Docs: dev/README.md's grooming paragraph (the check, what it drops, what it asks); no tour stop (the dev tools, not the app).
    Files: runner/shipcheck.py (new), runner/groom.py (begin keeps "by": "check"; note dedupe), runner/ts/groom.ts, runner/ts/groomworld.mjs, runner/ts/inbox.ts, runner/ts/buildworld.mjs, runner/ts/toolsworld.mjs, devboard/tests/test_shipcheck.py, runner/ts/tests/groom.test.mjs, runner/ts/tests/inbox.test.mjs, dev/README.md.
    Fits with: "The queue is a folder of item files…" (tools Queue 3) turns groom.py drop into a file delete and removes inbox.ts applyInbox: whichever builds second keeps the check, called from the pass's start instead of the apply. "A build that changed nothing to ship says "nothing to release"…" (inbox/tools) is the same incident seen on the board; no shared code.
    Confirmed: the maintainer, 2026-10-22: "yes queue it".
    Queued: 2026-10-22 10:35

16. **On a calm week the Usage card is a folded card, "USAGE · 42.4 % · 2.4 % to spare · calendar 44.8 %": one click opens the chart and "Builds may use"; the week under the calendar reads "to spare", not "behind".** *(M · behaviour)*
    The maintainer, 2026-10-22, looking at the dev board on a calm week: "where's the card and stuff", then "yes" to the folded card.
    Why: while calm() (devboard/hooks/components/Usage.tsx:117) holds, Board.tsx:126 (narrowColumn) draws only UsageLine and GateLine (Usage.tsx ~173-186: "USAGE [bar] 42.4 % 2.4 % behind · calendar 44.8 %", "GATE auto ▾ on pace"): no card frame, no week chart, no "Builds may use", no way to open them. The queued usage table ("The Usage card shows who used what in one table…", tools Queue 11) and the Day view ("A day on the week chart lights up on hover…", tools Queue 14) live inside the full card, so on calm days they would never show. "behind" reads as bad news when it means room left.
    What you'll see: on a calm week, Usage is a folded card like every other: its frame, the ▸, the title line "USAGE · 42.4 % · 2.4 % to spare · calendar 44.8 % · auto" (the gate's mode as a plain grey word, last, the first part dropped when the line is too narrow; "· pause at 56 %" kept where it pauses today). One click on the title line opens the full card (the 5-hour window, the week chart, the calendar row, "Builds may use", later the table and the Day view); another folds it. Your choice is kept like other cards' folds. When the week turns not calm, the card opens by itself, as the full card shows today. Everywhere the week is under the calendar it says "N % to spare" (the board, /progress "N points to spare"); over it, "N % ahead" as today; "on pace" as today.
    Expected:
    - Board.tsx: the UsageLine + GateLine branch goes; Usage is drawn in both layouts. UsageLine and GateLine go if nothing else uses them.
    - Fold: the card's fold key is "usage-calm" while calm() holds (folded at first: folds.ts FOLDS and FIRST_FOLDED), "usage" while not (open at first, as today). So a calm day starts folded, the turn to not calm opens it, and each choice is kept in view.folds (foldsio.ts) as other cards' are.
    - Title line: usageStatus() gives "<week %> · <pace> · calendar <N> %" then the mode word and "· pause at" as fit ~80 columns (memory sidebar-narrow: drop parts, never squeeze). No dropdown on the title line (one click, one thing: the click folds); the mode dropdown stays in the open card's "Builds may use" row.
    - Wording: paceWords() (Usage.tsx:58) says "N % to spare"; usage.py pace_words() (usage.py:571-573) and its docstrings' examples say "to spare"; the readers take both words, old state files too: reader/usage.ts:93's regex, gate.ts behindOf (:59); reader/words.ts:46 gives "N points to spare" for /progress.
    Tests (first, seen failing), devboard/tests: (1) calm week, no folds kept: one folded Usage card, its title line "42.4 % · 2.4 % to spare · calendar 44.8 %", no UsageLine/GateLine row; (2) a click on its title line: the full card with the week chart and "Builds may use"; the choice kept across a reload (foldsio); (3) not calm: the card open, whatever "usage-calm" holds; (4) "to spare" in paceWords, usageStatus, words.ts's /progress line and usage.py's words (test_usagegate.py or a usage.py words test); "ahead" and "on pace" unchanged; reader-usage.test.ts reads both "behind" and "to spare"; (5) the title line within 80 columns and the narrowest card.
    Docs and tour: dev/README.md:192 ("a calm week in one line" becomes the folded card), dev/specs/board-ghostty.md:26 (the calm one-line week); no tour stop (the board's own tools).
    Files: devboard/hooks/components/Board.tsx, components/Usage.tsx, folds.ts, gate.ts, reader/usage.ts, reader/words.ts, dev/usage/usage.py, devboard/tests (board.test.ts, usage.test.ts, folds.test.ts, reader-usage.test.ts, reader-words.test.ts, progress.test.ts, test_usagegate.py), devboard/.claude-plugin/plugin.json (minor), dev/README.md, dev/specs/board-ghostty.md.
    Fits with: tools Queue 11 adds "· builds go" / "· builds wait" to this folded title line and its table inside the card; tools Queue 14's Day view sits inside it; tools Queue 15 renames the mode words, so the title's mode word follows whichever builds second. None of them draws the calm card, so no fold.
    Confirmed: the maintainer, 2026-10-22: "1 yes" (to the folded Usage card with "to spare").
    Queued: 2026-10-22 11:15
17. **A failed release whose version has since been released starts no doctor** *(S · bug)*
   
    On 2026-10-22 the runner's and the bug runner's releases of v1.238.0 both failed at the README pictures, at 16:11 and 16:17. The first doctor fixed it and v1.238.0 was released at 16:24. At 16:26 the watchdog still started a second doctor for the bug runner's failure of the same v1.238.0, with nothing left to fix. `release()` in runner/ts/watchdog.ts should check whether the failed version is now tagged on origin; if it is, mark the line seen, say "release vX failed, since released", and start no doctor and no cut.
    Queued: 2026-10-22 17:52

18. **A build that changes the page takes the README pictures before it ships**
    *(S · bug)*
    On 2026-10-22 three releases failed at the README pictures, each found only at the cut: v1.237.4 and v1.238.0 (the gallery's state count), and v1.242.0 twice. In v1.242.0 the build "Queued is its own band" moved the queued PRs out of Your turn; on a phone's width they show as lines, so the phone shot waited for a card that never came. Each needed a doctor. When a built commit changes dashboard/ or docs/development/make-screenshots.sh, the runner should run docs/development/make-screenshots.sh in the build's folder before it ships the commit, and hand a failure back to the build session to fix.
    Queued: 2026-10-22 23:24

19. **The usage report counts a session's workflows and agents under it.** *(S · behaviour)*
   
    On 2026-10-22 usage.py's "biggest this week" showed "14.5 M <folder> session", then "8.8 M … workflow wf_830f7d9f-" and "8.1 M … workflow wf_947554f6-" as rows of their own. In fact one session spent 105.6 M that day (usage.py --session <id>): 14.9 M main loop, 88.6 M in 11 workflows, 2.1 M in 5 one-agent passes. The list is keyed by who() (usage.py:134), which names each subagent and workflow log apart, so the real biggest user never shows as one row.
    What you'll see: one row per session, its name if it has one, its total, and a short split: "105.6 M my-sync · 89 M in 11 workflows · 2 M in 5 agents". A session with no workflows or agents shows its total and name only.
    Rules: a log under <project>/<sid>/ (subagents/, workflows/<wf>/) counts for <sid>, the same files session_rows() (usage.py:117) reads for --session; the name comes from <sid>/custom-title.json, else the last "custom-title" record in <sid>.jsonl, else the folder as now. The split counts workflows by their folder and agents by their log outside workflows/. The % lines, the per-day line and the gate stay as they are.
    Tests (first, seen failing), dev/devboard/tests/test_usage_session.py's temp HOME: one session with its own log, two workflow folders and one subagent log, all this week: "biggest this week" shows one row with the sum of the four, its custom-title name and "in 2 workflows · … in 1 agent"; a second session without children is its own row; the old rows "workflow wf_…" and "subagent" are gone. Fails today: the report prints four rows.
    Files: dev/usage/usage.py (who(), the "biggest this week" block at :853, sharing session_rows()'s path rule), dev/devboard/tests/test_usage_session.py.
    Confirmed: the maintainer, 2026-10-22: yes.
    Queued: 2026-10-22 17:52
20. **A build puts new PR Watch code in its plugin and never raises the architecture counts.** *(S · behaviour)*
    The maintainer, 2026-10-22: "yes to both" (DECISIONS "New PR Watch work goes into its plugin from the start; a build that touches a loose file moves it." and "The architecture check is never raised.", 75ef667f). Why: no runner prompt says either rule, so builds kept adding loose files (197 in bin/ against 30 plugins) and raised tests/architecture.json with `--raise dashboard_bytes` in eight builds on 2026-10-22 alone.
    Where: (1) runner/prompt.md, the "Clean code is part of done" list, one new bullet: new code goes in `bin/<feature>/` (its api.py, README.md, tests/), never a new loose file in bin/ or a new block in bin/watch-prs.py, bin/prwatch.py or dashboard/server.py. A loose file the build changes that is under 200 lines moves into its plugin in the same build (ARCHITECTURE.md's "Where each file goes" names it). A bigger one gets its move-out queued next (`{TOOLS}/runner/queue-add.py`, "Move-out: <file> into bin/<plugin>/"). Never raise tests/architecture.json, by `--raise` or by hand: a count that grows means move or split the code. (2) runner/prompt-plan.md, step 3's "Files:" line: the same in one sentence, so the plan names the plugin, never a loose file to extend.
    Test (first, seen failing): runner/ts/tests/buildrules.test.mjs (new, read the way session.test.mjs reads step 4 of both prompts): prompt.md and prompt-plan.md each name `bin/<feature>/`, "under 200 lines" and "never raise tests/architecture.json".
    Files: runner/prompt.md, runner/prompt-plan.md, runner/ts/tests/buildrules.test.mjs (new). No Python file.
    Fits with: "A build that changes a screen runs ux-check's States and Words steps before it ships." adds to prompt.md's step 3; this one adds to the clean-code list, so they do not clash.
    Confirmed: the maintainer, 2026-10-22: "yes to both".
    Queued: 2026-10-22 23:24

21. **When sessions fail on login, the runners wait and start again by themselves once login works.** *(M · behaviour)*
    Seen 2026-10-22 17:32-17:35 (state/queue.log): the account briefly lost Claude Code access. Every session ended after 1 reply and 0.00 M units with "Your organization has disabled Claude subscription access for Claude Code · Use an Anthropic API key instead, or ask your admin to enable access" (sessions/20261022-173225-build.txt). The bug, queue and tests runners each tried once more on Opus, then stopped: "the build session did not finish". The watchdog's doctors failed the same way: "left for the maintainer (no result line)", and the bug runner's stop was "the 4th in 12 h". Nothing started again until the maintainer ran run-queue.sh start about 20 min later. health.py's "Claude's login" stayed green: `claude auth status` still said loggedIn.
    What you'll see: queue.log and the dev board say one line, "login failed at 17:32, waiting", then "login failed at 17:32, waiting; started again at 17:58". No doctor, no "left for the maintainer", no parked item, no Opus retry.
    Rules:
    - A login failure is known by its words in the last lines of a session's answer or stderr: "disabled Claude subscription access", "Please run /login", "Invalid API key", "OAuth token", "credit balance" (only once the API credit fallback is spent or was off), and the login words OFFLINE has today ("not logged in", "failed to authenticate"). One LOGIN regex beside OFFLINE and CREDIT in runner/ts/session.ts:83-91, a `login` flag on SessionEnd (endLines word "login"), set where limited/offline/credit are (:222). The credit fallback (:202) still goes first.
    - A login end is a wait, never a failure: the item is set aside and built again on the same base, as for offline (buildloop.ts:292, toolsloop.ts:153), with no try counted. plan.ts failed() (:45) and :63 skip it (no Opus retry); ship.ts:82 and toolsland.ts:287 give no second fix session and no park. The lane never stops on it.
    - The first login end writes state/login-failed ("<time>") and says the line once. waits.ts whyNot() (:35) holds every Claude session start while that file is there, as a red health check does, so every lane and the doctor wait.
    - The check: one probe, `claude -p "Say ok"` on the cheapest model (haiku, low effort, no tools), at most every 5 min, run by whyNot()'s caller while the file is there. It works: the file goes, the line "…; started again at HH:MM" is said once, and each waiting lane goes on in its own loop.
    - doctor.ts:80: a doctor that ends on login is "again" (as the usage limit), never a try, never "left for the maintainer". watchdog.ts down() (:95): a lane that stopped anyway with a login end in its last session gets no doctor; it starts again (startLane, the run-queue.sh start path) once the probe works.
    Tests first, each seen failing, in runner/ts/tests: session.test.mjs (the 17:32 answer gives login, not offline or "no result line"); buildloop.test.mjs and toolsloop.test.mjs (a login end: no stop, no park, the same item again after the probe works); plan.test.mjs (no Opus retry); watchdog.test.mjs (a doctor ending on login: no try counted, no "left for the maintainer"); a waits test (held while state/login-failed, one probe per 5 min, the two lines said once each).
    Docs: dev/specs/watchdog.md (a login failure: no doctor, the lane waits), dev/README.md (the waits list beside the health check).
    Files: dev/runner/ts/session.ts, waits.ts, waitsworld.mjs (the probe), buildloop.ts, toolsloop.ts, plan.ts, ship.ts, toolsland.ts, doctor.ts, watchdog.ts.
    Confirmed: the maintainer, 2026-10-22: yes.
    Queued: 2026-10-22 19:42

22. **The queue is a folder of item files, parts 3 and 4: the app's lanes switch to dev/queue/<lane>/, then the inbox and the lists removed.** *(XL · behaviour)*
    The maintainer, 2026-10-21: "where do you store queue items and one more thing the point of the queue is meaningless if you have an inbox, the point of the queue is to add items to it", then "queue as a folder, ok". Today the app's Queue and Bugs are lists in WORK.md (repo root), the tools' queue is dev/work.md's list; new items wait as files in dev/inbox/, inbox/bugs/, inbox/tools/ (untracked) and a runner applies them at its next pass, pushed to main alone, because a WORK.md push during a runner's release makes it re-cut and stop (memory batch-queue-pushes, 2026-10-21). An agent has to know that dance; an item waits hours unseen.
    Built in 4 parts (XL): 1. the board and /progress read the folder (the lists while it is empty); 2. the switch of the tools lane: the folder, queue-add --lane tools, the migration, the tools runner picks and moves files; 3. the switch of the other lanes (app, bugs, tests): their queue-add, migration, pick, ship, park, stop and requeue (and landed.ts, requeued.ts, errors.ts, toolsdone.ts, building.ts, lanes.ts, asks.ts read the folder and the `queue` branch: they need the done/ folder and its commits); 4. the old code and the lists removed, the docs and rules.
    Part 1 built 2026-10-22: the board and /progress read dev/queue/<lane>/, the lists while it is empty.
    Part 2 built 2026-10-22: the tools lane. dev/queue/ is the worktree of the branch `queue` (runner/queuedir.py; dev/.gitignore, setup.sh and run-queue.sh start make it); `queue-add.py --lane tools` writes dev/queue/tools/<name>.item and pushes on `queue`; `queue-migrate.py tools` moves work.md's Queue and the tools' inbox into files at the tools runner's first start (then `tools-work.py unqueue` takes the Queue out of work.md); the tools runner picks the first file by the queue rule (runner/ts/queuedir.ts), a landed item's file moves to done/tools/, a part built replaces its file (state/items/tools-<slug>.item), a parked item's file is deleted after its text goes under Waiting; groom.py drop tools deletes the file. The `queue` worktree sits inside the clone's dev/, so core.hooksPath dev/git-hooks does not resolve there (no hook runs; queue-add.py scrubs itself); ../pr-watch-queue would work as well and is not needed.
    Next, part 3: the app, bugs and tests lanes (buildloop pick, ship.py --remove, park, stop, requeue, bugitems, errorsloop, docsweep for the app, the board readers landed/requeued/errors/toolsdone/building/lanes/asks).
    What you'll see: (1) adding an item is one file in dev/queue/<lane>/, there at once, on the board at its place; (2) no Inbox row and no "come in" rows anywhere; (3) WORK.md and dev/work.md keep Resume here, In progress, Waiting for the maintainer, Later, Rules and Done, with no Queue or Bugs list.
    Expected:
    - Where: dev/queue/app/, dev/queue/bugs/, dev/queue/tools/, dev/queue/tests/ (the tests runner's lane), dev/queue/done/<lane>/. The app's items live under dev/, not the repo root: they are dev tooling, the app never ships dev/ (DECISIONS "The dev tools are part of the repo, as dev/"), and the board, the runners and setup.sh find everything from one root.
    - A file: <slug>.item, no number in its name (the order is computed, never written): the item text as today (bold title, *(size · kind)*, the body, "Pinned: …", "Queued: YYYY-MM-DD HH:MM"). A change to an item is an edit of its file; a drop is its deletion. Order rules stay groom.py's (turns S S S M M L from state/queue-turns.json, tests gets its own turn, the 3-day jump, pinned first, move-outs last in their size).
    - Git, tracked on a branch of its own: dev/queue/ is the worktree of a branch `queue` (no shared history with main), ignored by main (dev/.gitignore). Adding commits and pushes to `queue` only, so main never moves and no release re-cuts or stops; one file per item means a rejected push rebases and pushes again with no clash (3 tries, then said in queue.log). Tracked, not untracked state/: the queue must follow the clone to another Mac (the maintainer, 2026-10-13: "I want to be able to continue development from any github host or machine"). Builder: check the nested worktree with check.sh's clean-worktree rule and the commit hook (stringscrub), and say in the commit if a sibling folder (../pr-watch-queue) works better.
    - One order, one code: the runners' pick, the board and /progress compute the same order from the same files. Port groom.py's order (order, rank, turns, the jump, the pins) to one TypeScript module the runner and the board both import (the reader the runner already reads with); groom.py sort and its list writing go; queue-add.py prints the place by calling it through node, as board/progress.py does.
    - Adding: runner/queue-add.py <name> <item file> --lane app|bugs|tools|tests (default app; a wrong lane is refused naming the valid ones) writes dev/queue/<lane>/<name>.item with its Queued: line, scrubbed (stringscrub), commits and pushes on `queue`, prints the place. Every writer goes through it: docsweep.py, the tests job's queueBugs (bugitems.ts), errorsloop (--force, "already" when a file has the title), doctors, the groom's drops. A hand-written file in the folder works too: the next read takes it, and the next runner pass commits it.
    - Picking: each runner takes the first file of its lane by the order, at the pass's start (no apply step). The rules that compare the item's text at the pass's start ("unchanged", parts' "Part N" lines) read the file. Ship: the file moves to dev/queue/done/<lane>/ with a "Shipped: vX (sha)" line (tools: "Done: <sha>"), one `queue` commit "done: <title> (<sha>)". Park, stop, requeue and Waiting for the maintainer move the file where they move the item text today.
    - Goes: dev/inbox/ (all three), runner/inbox-apply.py, runner/ts/inbox.ts's applyInbox and saveQueue (the "WORK.md: queued …" commit and push), runner/queuefile.py, queue-insert.py, queue-remove.py, workmd-merge.py, queue-order.py if only the lists use it, the Waiting card's Inbox row, the groom's list-writing; the Queue and Bugs lists in WORK.md and work.md. WORK.md's In progress "Next:" lines stay (nextline.py).
    - Board and /progress: devboard/hooks/reader/queue.ts, tools.ts, items.ts, asks.ts, building.ts, lanes.ts, requeued.ts, errors.ts, landed.ts ("dropped" = the file deleted on `queue`; "still queued" = the file exists), progress.ts read dev/queue/; toolsdone.ts reads the `queue` branch's "done: …" commits (today main's "work.md: <title> done (<sha>)"; the old ones still count); Released is untouched (tags).
    - Migration, once (a script run at part 2's first start, then deleted): every item in WORK.md's Queue and Bugs, dev/work.md's Queue and the three inboxes (removals applied first) becomes a file, text unchanged, Pinned and Queued lines kept; one without a Queued line gets it from git as "The items already in PR Watch's WORK.md (Queue, Bugs) get their Queued line once, from git" does (nothing left if that shipped); "<test> fails on vX" bugs go to tests/ if the tests runner has shipped. If dev/tests-work.md and inbox/tests/ exist, they move to dev/queue/tests/. Counts before and after said in queue.log; any mismatch stops the migration with nothing removed. The old lists go in the same main commit as the switch; work.md's Done section stays as history.
    - Rules to update, each with the maintainer's 2026-10-21 words above, the old words kept as one history line:
    DECISIONS.md "Bugs have their own list and their own runner." (2026-10-06, "I want a separate queue for the bugs"): dev/queue/bugs/, not WORK.md's list.
    DECISIONS.md "Each queue is ordered by turns over size …" (2026-10-21): over the folder's files; queue-add.py writes Queued:, not inbox-apply.py; the tests lane's turn.
    DECISIONS.md line 3 ("What is being built is in WORK.md") and a new entry for the folder and the `queue` branch.
    Memory batch-queue-pushes (2026-10-21): gone, adding never moves main; only hand edits of WORK.md's other sections still batch.
    Memory check-queue-before-queuing (2026-10-19, "check the queue itself, maybe it is already queued"): grep dev/queue/; change an item by editing its file, remove+add goes.
    Memory grooming-means (2026-10-13, "grooming the queue means checking that all items agree with the latest decisions"; 2026-10-19 groom after each add): read dev/queue/; drop = delete the file.
    Memory queue-order (2026-09-30, 2026-10-21) "How to apply": queue-add.py --lane into dev/queue/<lane>/, no inbox.
    Memory tools-queue (2026-10-07): the tools' queue is dev/queue/tools/, not work.md's list.
    Each one's MEMORY.md line (dev/memory/ and Claude's auto-memory folder of this repo under ~/.claude/projects/), CLAUDE.md ("the Bugs and Queue lists"), WORK.md Resume here step 3 and the Bugs intro, dev/work.md's intro, dev/README.md ("Adding to the queue", the inbox paragraphs, grooming, the folders list), the progress skill (.claude/skills/progress/SKILL.md: "what waits in the inbox"), runner/prompt*.md and charter.md where they name the lists or the inbox.
    Tests (runner/ts/tests/, devboard/tests/):
    - Adding while a runner runs: a fake release cut in progress, queue-add.py adds two items; main's sha is unchanged, the cut is not re-cut, both files are on `queue`. Two adders at once: both pushed, no clash.
    - Pick order from the folder: 4 S, 3 M, 2 L files, a Pinned first and a 73-hour-old L: the runner's first item and the board's list match the turns test of groom (pinned, the jump, then S S S M M L).
    - Migration: a WORK.md with Queue, Bugs and a work.md, plus inbox files with a removal: every item is a file with its text, every Pinned and Queued line kept, the removed one gone, counts equal; a count mismatch removes nothing.
    - Board and /progress: the Queue, Bugs, Tools and Tests cards and `progress.py --json` read the folder; a new file shows at its place at the next read; a deleted file shows as dropped; a done file shows under Done.
    - queue-add.py --lane tools writes dev/queue/tools/ only; --lane nonsense is refused naming app, bugs, tools, tests.
    Docs and tour: dev/README.md, dev/specs/devboard.md; no tour stop (the dev tools, not the app).
    Files: runner/queue-add.py, runner/groom.py, runner/paths.py, runner/ts/inbox.ts, buildloop.ts, toolsloop.ts, toolsland.ts, ship.ts, park.ts, pass.ts, stop.ts, rebase.ts, fix.ts, bugitems.ts, errorsloop.ts, doctor.ts, docsweep.ts, groom.ts, appcloud.ts and their *world.mjs; runner/tools-work.py, nextline.py, park.py, requeued.py, errorstore.py, live.py, tools-flight.py, ship.py, settings.py, docsweep.py; run-queue.sh, setup.sh, dev/.gitignore; devboard/hooks/reader/ (above) and components/Waiting.tsx, Banner.tsx; board/progress.py's read; the tests named above.
    Took in (removed from the queue): "queue-add.py takes the tools lane, so an item for the dev tools lands in inbox/tools/ like the feature and bugs ones." (its queue-insert bug goes with queuefile.py) and "Each queue card shows its runner's inbox items at the place they will land, an amber ◌ for a number; the Inbox row counts all three inboxes." (no inbox left). Changed by remove+add: the tests runner item (its queue is dev/queue/tests/) and the lane headings item (no inbox rows).
    Pinned: after "The runners go back to the subscription by themselves when the API credit runs out" (the maintainer, 2026-10-22: "also pin the queue is a folder of item files"; after the fallback: "move the fallback after the tests runner")
    Confirmed: the maintainer, 2026-10-21: "queue as a folder, ok".
    Queued: 2026-10-21 00:51
23. **A day on the week chart lights up on hover, and a click opens the Day view on that day, with its hours split by who; ‹ › walk the days.** *(M · feature)*
    The maintainer, 2026-10-21: "I want to be able to hover on a day of the week, and zoom in on day view for that day", then "opening the day view, the existing one, zoom in on the chart, not show usage, but I also like the usage so...". Today the Day view (Week ▾ › Day, components/DayChart.tsx, dayview.ts) shows only the day that holds now.
    What you'll see (mockup dev/mockups/usage-modes/usage-modes.png, panels 6, 7 and 11): hovering a day's column on the week chart lights it and shows a box: "Tue 20 Oct 18.6 % · 3.8 % over the 14.8 % allowed", builds, your sessions and PR Watch that day, "click: zoom in on Tue". A click switches the dropdown to Day on that day: the same day chart (all, builds, the calendar, the builds' own line; the zig-zag only on today), "‹ Mon  Tue 20 Oct, 07:00 to 07:00  Wed ›  back to the week", the day chart counts that day's own use from 0 at 07:00 (not a slice of the week), so the day fills the chart, its area under all use in the week chart's three bands (bottom to top builds, PR Watch, your sessions, the same colours), with the line the week allowed that day ("allowed 14.8 %") and the builds' line ("builds' line 10 %") over them on a surface ring, each named at its end; under the chart a band of that day's hours stacked in the same colours and order; a legend line "▌ builds 4.4 %  ▌ PR Watch 7.2 %  ▌ your sessions 7.0 %  that day", and that day's table: that day and an hour at most per row, then "the week allowed 14.8 % that day" and the builds against their line.
    Rules: days run from the reset's hour (07:00) as the table's "today"; a day after now is not offered; Day picked from the dropdown still opens today. The Day view's scale is that day's use from 0 at 07:00 for every day, today included (the zig-zag and the room ring draw on the same scale).
    Tests: hover over Tue lights only its column and its numbers; click opens Day on Tue; ‹ and › stop at the week's first day and today; the band's hours add up to the day's row. The day chart starts at 0 at 07:00 and its top is that day's all; its bands add up to it.
    Docs and tour: dev/specs/board-ghostty.md Day view section, dev/README.md's Usage card line; no tour stop (the board's own tools).
    Files: devboard/hooks/components/WeekChart.tsx, components/DayChart.tsx, dayview.ts, daychart.ts, hit.tsx or headclick.ts (the hover and click), listsio.ts (the picked day kept), devboard/tests (dayview.test.ts).
    Needs first: "usage.py's series gives PR Watch's use and your sessions' as a course over the week" and "The Usage card shows who used what in one table" (its bands and colours).
    Confirmed: the maintainer, 2026-10-21, the two quotes above. Then, to frames 9-11 (the bands, the Day view from 0 at 07:00): "all looks good".
    Queued: 2026-10-21 00:51

24. **An In flight card shows each check and fix as its own row: a failed check with its first error, the fix, the check again.** *(S · behaviour)*
    Why: 2026-10-22 the tools card said "Check · 72 min · the runner's own check" for "The queue is a folder of item files, parts 2 and 3". Its first check failed at 22:29 ("[tools]   check failed: (readers)"), a fix session ran until 22:56 ("fix session: READY 3f59cd9 … fix", "rebased on main: de8d1f1"), then the check ran again. The card never showed the failure or the fix: one Check row counts from 22:02 (state/tools-flight.json at.check), and the next check call drops record.failed. The maintainer: "Can Check/Fix label alternate so that it's visible what it does".
    What you'll see:
    ```
    ✓ Build    138 min   built
    ✕ Check    27 min    failed: <first failing test>
    ⠿ Fix      3 min     fixing what the check found
    ○ Check 2  –         again after the fix
    ```
    - Each run is its own row: Check, Fix, Check 2, Fix 2, Check 3; a rebase session between them is a Rebase row. A failed check keeps its first error line, so you see why it went back.
    - The running row names what runs now, with its own minutes; the folded title line (Lane.tsx:41) says Fix while a fix runs.
    - Once it passes, the rows stay on the card through Merge/Live (tools) and Push/Release (runners), so you see how many rounds it took.
    - Every In flight card: features, bugs, tests and tools. With one clean check, the card is as today.
    Where: no Python. The rows come from queue.log in TypeScript; tools-flight.py and the record stay as they are.
    - A new reader/rounds.ts: rounds(log, lanePrefix, from) reads the lane's lines after the item's build READY line. Tools: "check passed", "check failed: <why>" (runner/ts/toolsland.ts:146,150), "fix session: READY", "rebased on main" (:138). Runners: "<sha> parses / does not parse / passes test_docs / fails test_docs" (reader/shipping.ts:11 CHECKED), "fix session: READY", "rebase session: READY". Each row: name, state, minutes from its line times, detail. A fix's start is the failed check's line; the first check's start is at.check (tools) or the build READY line (runners).
    - First error line: the first failing test in the check's log (tools: sessions/tools-check-<slug>.log, toolsland.ts:276; ship: the log ship.ts names), else the queue.log words after "failed:" / "fails".
    - reader/tools.ts stages() (:89) and reader/flight.ts checkStage() (:39) put the rows in place of the one Check; failedCheck() (tools.ts:113) goes, the rows replace it.
    - stages.ts filled() (:41): a row the list does not name goes right after the stage it follows (Check), not at the end. Names stay unique (Check 2), so StageCard keys (components/Flight.tsx:36) hold.
    Tests (first, seen failing): devboard/tests/reader-tools.test.ts: the 2026-10-22 lines (build READY 22:02, check failed 22:29, fix READY 22:56) at 22:59: rows Check failed 27 min "failed: (readers)" or the log's first test, Fix done 27 min, Check 2 running 3 min; today one Check row. devboard/tests/reader-flight.test.ts: "abc1234 fails test_docs", "fix session: READY def5678 fix", "def5678 passes test_docs": Check failed, Fix done, Check 2 done; a clean "parses" item has one Check row as today. stages test: filled() puts Fix and Check 2 right after Check.
    Docs: dev/specs/devboard.md, the In flight paragraph (line ~88): one line on the check and fix rows. No tour stop (the dev tools).
    Files: devboard/hooks/reader/rounds.ts (new), reader/tools.ts, reader/flight.ts, stages.ts, components/Lane.tsx if the title line needs it, devboard/tests/reader-tools.test.ts, reader-flight.test.ts, dev/specs/devboard.md.
    Fits with: "An In flight card sees its runner's plan session" (reader/building.ts, the Build stage) and "A build that changed nothing to ship says nothing to release" (the Release stage): other stages of the same card, whichever builds second keeps both.
    Confirmed: the maintainer, 2026-10-22: "yes queue it", to the four rows above.
    Queued: 2026-10-22 23:24

25. **The groom asks to rewrite a queued app item that extends a loose file or raises the architecture counts.** *(S · behaviour)*
    The maintainer, 2026-10-22: "yes to both" (DECISIONS "New PR Watch work goes into its plugin from the start; a build that touches a loose file moves it." and "The architecture check is never raised.", 75ef667f): "Queued items name the plugin, never a loose file to extend"; "nobody raises the number". The groom checks items against DECISIONS in general, but no rule names these two, and the Queue holds items that do both (the font-size tokens item asks to `--raise dashboard_bytes`; several items name loose bin/*.py files).
    Where: runner/ts/groom.ts, foldRules, the queues scope only, a new rule (d): an item in the Queue or Bugs that names a loose bin/*.py, bin/watch-prs.py, bin/prwatch.py or dashboard/server.py as the place for new code (in "Files:", "Where:" or its text), or asks to raise tests/architecture.json (`--raise`, "raise dashboard_bytes"), is asked about: `groom.py ask <queue|bugs> "<title start>" "names loose <file>: rewrite to name its plugin"` or `"asks to raise <count>: rewrite to move or split the code"`. A bug fix inside a loose file and a "Move-out:" item are not asked about. The groom never rewrites the item itself.
    Test (first, seen failing), runner/ts/tests/groom.test.mjs: groomPrompt(…, 'queues', …) names "loose", "its plugin" and "tests/architecture.json"; the tools scope's prompt names none of them.
    Files: runner/ts/groom.ts, runner/ts/tests/groom.test.mjs. No Python file (it calls groom.py ask as today).
    Fits with: "A pin can name an item whose title has quotes in it." edits rule (c) in the same function, and "The queue is a folder of item files, parts 2 and 3" (building now) changes the fold's how: whichever builds second keeps both.
    Confirmed: the maintainer, 2026-10-22: "yes to both".
    Queued: 2026-10-22 23:24

26. **A test_architecture failure queues a bug that moves or splits the code, never a raise.** *(S · behaviour)*
    The maintainer, 2026-10-22: "yes to both" (DECISIONS "The architecture check is never raised.", 75ef667f): when `test_architecture` fails, the tests job queues "<file> grew past its limit in vX.Y.Z", and that bug moves or splits the code. Today runner/ts/bugitems.ts writes the generic "fix the code or the test" item, and the line counts were raised by hand from it (dfaa95fe). No dev code or prompt runs `--raise` today; that path is tests/test_architecture.py's own (its app item: "The architecture check can no longer be raised").
    Where: runner/ts/bugitems.ts, queueBugs: a failure of `test_architecture.Ratchet.*` becomes its own S · bug item, never folded into the file's "test_architecture fails on" item. Title: "<file> grew past its limit in <tag>.", the file the error names after " : " (a cut "…" dropped), else the test's short name (the dashboard's bytes, gh_runs, …). Text: found on the release, the first error, "Alone: `tests/run.sh <test>`" (so a later release finds it queued), and "Move or split the code back under its limit, into its plugin (ARCHITECTURE.md names it). Never raise tests/architecture.json (DECISIONS \"The architecture check is never raised\")." Every other test_architecture item gets that last sentence too.
    Tests (first, seen failing), runner/ts/tests/bugitems.test.mjs: (1) a Ratchet failure "921 not less than or equal to 905 : bin/background.py…" on v1.237.2 queues "**bin/background.py grew past its limit in v1.237.2.** *(S · bug)*" with "Never raise"; (2) a Ratchet and a Placed failure in one run give two items, the Ratchet one not folded; (3) no item the tests job writes for test_architecture contains "--raise" or "raise dashboard_bytes"; (4) the same failure on the next release is said "already queued".
    Files: runner/ts/bugitems.ts, runner/ts/tests/bugitems.test.mjs. No Python file.
    Fits with: "The queue is a folder of item files, parts 2 and 3" (building now) changes how bugitems.ts adds an item: whichever builds second keeps both.
    Confirmed: the maintainer, 2026-10-22: "yes to both".
    Queued: 2026-10-22 23:24

27. **TypeScript: the dev session's two hooks and board/progress.py go.** *(S · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 15. hooks/session-size-reminder.py (44 lines) and hooks/resume-after-clear.py (117), written into .claude/settings.local.json by setup.sh; board/progress.py (28), which only hands its arguments to devboard/progress.mjs for the progress skill.
    Port: the two hooks into dev/hooks/*.mjs, run by node; setup.sh writes the new hook commands and swaps the old ones it finds (it changes only what is missing or old). The progress skill (.claude/skills/progress/SKILL.md) and every mention call node devboard/progress.mjs (through run-queue.sh progress) and board/progress.py goes.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_resumeclear.py, test_progress.py and test_setup.py's hook cases to node tests, same cases.
    Files: dev/hooks/session-size-reminder.py, resume-after-clear.py, dev/board/progress.py (deleted), their .mjs (new), dev/setup.sh, .claude/skills/progress/SKILL.md, runner/ts.sh, relayout-cutover.sh, prompt-tools.md, dev/python-left.txt, dev/README.md.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
28. **NOW's Pause and Session sit right after each runner's %, last on the row, not at the card's right edge.** *(S · polish)*
    The maintainer, 2026-10-20, on the Runners card's NOW (devboard/hooks/components/Runners.tsx, its Now): "pause and session would be nice to align to the left", then "I meant aligned to the left, but next to the percent, let those buttons be last elements of that row". Mockup R: dev/mockups/settings-sep/settings-sep2.png.
    Expected: each runner row reads "● name   status   N %  [ Pause ] [ Session ]", the buttons two spaces after the % column, the same column on every row; the gap that pushed them to the right edge goes. "others" and the watchdog line keep no buttons. The title line's [ Pause ] [ Stop ] stay at the top right.
    Tests: a runner row's [ Pause ] starts two columns after its "%"; every runner row's buttons start in the same column; clicks still pause and open the session.
    Pinned: last (the maintainer, 2026-10-22: "move the polish to the bottom")
    Confirmed: the maintainer, 2026-10-20: "yes on the runners pause/session".
    Queued: 2026-10-21 00:51

29. **The board's SETTINGS card draws each runner in its own thin box, each value with its name, workflows and cloud as rows under a dotted line.** *(S · polish)*
    The maintainer, 2026-10-20, on the SETTINGS card (devboard/hooks/components/SessionSettings.tsx, one table since aa903a2): "I don't like this layout, no clear separations"; on mockups A/B/C "I like B too, visually, but it can be better, columns are unclear"; on B1/B2/B3 "caps doesn't look good and it isn't centered in the cell, what if we put workflows and cloud in the same column and same color as plan and build"; then "E3". Mockup E3: dev/mockups/settings-sep/settings-sep3.png.
    Expected, per runner: a thin box (the board's inner-box colour) with the runner's name bold in its colour on the top border, then " · builds · fixes · …" in grey. Inside, no column heads: "plan" and "build" in yellow in a label column wide enough for "workflows", then grey "model" before the model ▾ and grey "effort" before the effort ▾ (its words as today, "by size: S medium, else high ▾"), the effort lined up on both lines. Then a dotted rule (┄, faint) across the box, then "workflows" and "cloud", each its own line, yellow in the same label column, its switch (○ off grey, ● on green) where the model stands. One empty line between boxes. No capital headings left in the card but its title. Within 80 columns (memory sidebar-narrow); the under-79 stacked fallback keeps its rule.
    Tests: each runner has its own box with its name on the top border; no MODEL/EFFORT/WORKFLOWS/CLOUD heads; plan and build lines carry "model" and "effort" with the effort in one column; workflows and cloud are yellow labeled rows after a ┄ line, and a press still flips them; the widest line fits 80 columns.
    Pinned: last (the maintainer, 2026-10-22: "move the polish to the bottom")
    Confirmed: the maintainer, 2026-10-20: "E3".
    Queued: 2026-10-21 00:51

30. **The dev board groups its cards under one heading per lane: Features, Bugs, Tests, Tools; the top group, with Sessions and Released in it, has no heading.** *(M · polish)*
    The maintainer, 2026-10-21: "group sections in cards by build, bug, test". Mockup, the agreed look: dev/mockups/tests-lane/tests-lane.png (yes, 2026-10-21; middle and right panels).
    What you'll see: (1) the top group first, with no heading line: Runners, Stuck, Usage, Waiting on the side, Sessions, Released; then four headings, Features, Bugs, Tests, Tools, each a line with the lane's state and count; no "Shared" and no "Log" heading anywhere; (2) under Features, Bugs, Tests and Tools their In flight and Queue, nothing else mixed in; (3) the Tests heading also says "Last run vX · N failing · M queued", where the Tests job card was.
    Expected:
    - Top group, no heading line (the maintainer, 2026-10-21: "sessions and released go into shared, but there will be no shared heading and no log heading, cause it's on top, the first one"): Runners, Stuck, Usage, Waiting on the side, Sessions, Released. Features, Bugs, Tests, Tools: heading line (state and count), then In flight, then Queue. The mockup tests-lane.png differs in this one point: it shows a Shared and a Log heading; build without them.
    - Tests heading: "Last run vX · N failing · M queued" replaces the Tests job card (its Start, Pause and the suite log pane move onto the heading's line).
    - A heading folds and unfolds with the board's existing fold behaviour; no pills. Sidebar width about 80 columns; nothing wraps worse than today.
    Needs the tests runner item ("A tests runner works the failing tests from its own queue…") for the Tests lane's data; build after it. Until its queue exists the Tests heading reads the tests job's state alone.
    Tests: devboard/tests: the top group first with no heading line and Sessions and Released in it, then the four lane headings in the order above, and no "Shared" or "Log" heading; each card under its lane; Tests' last-run line from state/tests-job.json and the tests queue; at 80 columns no line is cut except by the existing hover rule.
    Docs and tour: dev/README.md (the board's layout), dev/specs/devboard.md; no tour stop (the board's own tools, not the app).
    Files: devboard/hooks/lanes.ts, devboard/hooks/components/ (a LaneGroup heading, Lane.tsx, the Tests job card removed), devboard/hooks/reader/ (tests lane), devboard/tests, each file at most 300 lines.
    Pinned: last (the maintainer, 2026-10-22: "polish, move it to the bottom")
    Confirmed: the maintainer, 2026-10-21: yes to the mockup and "group sections in cards by build, bug, test".
    Queued: 2026-10-21 12:26

31. **"Builds may use" has five choices, not eight: no limit, keep for me, even to the reset, a day at most, follow the week.** *(M · feature)*
    The maintainer, 2026-10-21: "need to rethink and redesign all those infos in different usage dropdown choices", then "merge into five" (picture 8 of the mockup). Today's eight overlap: three builds' lines (budget, rate, auto) and three kept shares (work days, fixed share, auto (daily)).
    What you'll see (mockup dev/mockups/usage-modes/usage-modes.png, panels 1-5 and 8): the dropdown's five rows, each with what it does this week in its verdict's words. no limit (was the whole week). keep for me (was work days, fixed share, auto (daily)): "8 % ▲▼ kept for you per work day left (Thu, Fri: 16 %)" and "[off] use my learned work day instead: 12.2 %"; builds stop where all use reaches 100 % less that. even to the reset (was budget and auto): "40 % ▲▼ of the week for builds, spread to the reset", auto's curve under "› curve shape" (5 % a day at first, corner, free from Fri 17:00). a day at most (was rate): "10 % ▲▼ a day for builds, unused does not carry over". follow the week (was up to the calendar): its two boxes, its curve under "› curve shape".
    Rules: gate.json maps once from the old mode (whole: no limit; workdays, share, auto-daily: keep for me, auto-daily with learned on; budget, auto: even to the reset, auto keeping its curve numbers; rate: a day at most; calendar: follow the week); every number is kept. usage/usage.py, budget.py, curve.py and the board's gatemode.ts, gate.ts, budget.ts give the same answer for the five (one shared fixture, as the curves have). The fixed share and auto (daily)'s even spread go: per work day and even to the reset cover them.
    Tests: each old gate.json maps to its new choice with its numbers; each choice waits and goes where the mockup says (Wed 19:00 numbers); Python and the board agree on the fixture.
    Docs and tour: dev/README.md's "Builds may use" table (five rows), dev/specs/board-ghostty.md; no tour stop (the board's own tools).
    Files: dev/usage/usage.py, budget.py, curve.py, pieces.py (auto (daily)'s pieces go), devboard/hooks/reader/gatemode.ts, gate.ts, budget.ts, components/BuildsMay.tsx, devboard/tests (gate, budget, curve cases), devboard/tests/test_usagegate.py, test_usageauto.py.
    Needs first: "The Usage card shows who used what in one table".
    Confirmed: the maintainer, 2026-10-21: "merge into five choices (picture 12)".
    Queued: 2026-10-21 00:51


32. **TypeScript: the Python tests of check.sh, setup.sh and the prompts move to node tests; check.sh's Python part runs only the kept picture tests.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 19. devboard/tests/test_check.py, test_promptskills.py, test_cleanup.py, cleanup.py, test_setup.py and wordskit.py (777 lines) test bash and prompt text from Python.
    Port: into runner/ts/tests/*.test.mjs, same cases and fakes (a fake gh, npm and claude first on PATH, temp HOME). Once no other Python test is left (whichever port removes the last one does it), check.sh's readers part runs only the kept tests (headless.py, test_contrast.py, test_mock.py); its header and dev/README.md say so, and dev/python-left.txt holds only the 9 keep lines.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same cases; the Python deleted in the same build, its line taken out of dev/python-left.txt. Nothing on screen changes.
    Files: the six files (deleted), runner/ts/tests/ (new files), devboard/check.sh, dev/python-left.txt, dev/README.md, dev/specs/ts-migration.md (marked done).
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
33. **Docs sweep: dev/specs/devboard.md.** *(S · docs)*
    The docs sweep of 2026-10-22 found this page no longer matching the app.
    - dev/specs/devboard.md
    - It still says runners' session settings: bug and tools runner, model and effort dropdowns, workflows button; it is SETTINGS is one table, MODEL EFFORT WORKFLOWS CLOUD, four runners: Queue, Bug, Tests, Tools, each a plan and a build line; effort has by size since v1.236.0.
    - It still says runner session names pr-watch-build, bugfix, tools, docs, triage, doctor; it is pr-watch-testfix (the tests runner) is one more since v1.236.0.
    Change only what drifted; the page's other words stay.
    Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
    Queued: 2026-10-22 14:51

34. **Move-out: the dev board's register.tsx split by concern, each file at most 300 lines.** *(S · feature)* No visible change.
    The maintainer, 2026-10-21: register.tsx is 375 lines; the rule is files ≤300 lines (memory clean-code-owner).
    Into their own modules, register.tsx keeping session.start, the two commands and the registerX wiring: (1) the read loop: ioOf, read, refresh and its one-at-a-time state, the two timers; (2) the toasts: the told/kept atoms, tell, dismiss; (3) the presses: endSession, openSession and sessionScript, clearErrors, openSuiteLog, doneSeen, picked, actions(); (4) the pane's ui.render hook and its drawing context.
    The engine's validate follows `$` only within one file: each moved function that spells `$` sits in the file of the hook that calls it, or becomes that module's own hook (ui.press, as sessionsio.ts and switches.ts do). hooks.json still loads register.tsx alone.
    Test: devboard/check.sh passes; the devboard tests (places.test.ts, sessionname.test.ts and the rest) pass unchanged; the board, /progress and the toasts behave as before.
    Files: devboard/hooks/register.tsx and the new modules beside it, devboard/.claude-plugin/plugin.json's version (patch).
    Queued: 2026-10-21 12:26



35. **TypeScript: the Python tests of sessions, the tests job, bug items and the board's small parts move to node tests.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 18. devboard/tests/test_session.py, test_testsjob.py, test_bugitems.py, test_errorsloop.py, test_cardfold.py, test_jsxname.py, test_park_tests.py and test_strings.py (724 lines) test TypeScript or bash from Python.
    Port: runner code's cases into runner/ts/tests/*.test.mjs, the board's (cardfold, jsxname) into devboard/tests/*.test.ts, strings.sh's into a node test; same cases and fakes.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same cases; the Python deleted in the same build, its line taken out of dev/python-left.txt. Nothing on screen changes.
    Files: the eight test files (deleted), runner/ts/tests/ and devboard/tests/ (new files), dev/python-left.txt.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
36. **The queue row under the pointer sits on a faint band, its text bold and its tag in the text colour, so it reads at once.** *(S · polish)*
    The maintainer, 2026-10-22: "can we highlight with something text in queues when I hover on them, for readability", then "B" to mockup dev/mockups/queue-hover/queue-hover.png (drawn by dev/mockups/queue-hover/make.py and render.mjs, which patch a temp copy of QueueList.tsx: the patch in render.mjs's PATCH is the look to build).
    What you'll see: on every queue list of the dev board (Queue, Bugs, Tools, any list QueueList.tsx draws), the row under the pointer gets a faint background band across the row's inner width, its text bold (the number at full brightness) and its tag ("S · feature") in the text colour. The title is still drawn whole, as today. The band follows the pointer and is gone when the pointer leaves the list.
    Expected:
    - devboard/hooks/components/QueueList.tsx itemLine (lines ~80-92): for the hovered item (`!i.building && i.title === hover`), each Line of its row (the first and every wrapped line) is wrapped in a Box with backgroundColor "userMessageBackground" (the theme's own: dark 55,55,55, light 240,240,240); each text seg bold, its href kept; the faint/fade colour and kindSeg's colour dropped on that row, so number, tag and title draw in the text colour. render.mjs's PATCH (the `hot`, `lit` and `band` lines) is the change; reuse it.
    - Paint it from the existing hover message (queuehit.tsx's { hoverAt } → input.ts hoverHere → view.hovers → QueueList's `hover` prop), not the engine's own hover: the click layer sits over the rows.
    - Every text on the band passes 4.5:1 in the dark and light themes (text on 55,55,55 and on 240,240,240). Not on the building row, the pause lines or the pause preview row.
    - QueueList.tsx stays ≤300 lines (155 today).
    Tests (first, seen failing), devboard/tests/queuehover.test.ts: with the pointer on row 2's title in hit-queue, its row (all its lines) has the userMessageBackground band, bold text and the tag in the text colour (no kind colour, no fade); the other rows are unchanged; with no pointer, and after the pointer leaves, no row has the band. The same on the bugs and tools lists.
    Docs: dev/README.md's queue card line (the hovered row's band), one line; no tour stop (the dev tools, not the app).
    Files: devboard/hooks/components/QueueList.tsx, devboard/tests/queuehover.test.ts, dev/README.md, devboard/.claude-plugin/plugin.json's version (patch).
    Fits with: "Every cut line on the dev board shows its whole text on hover, as a queue item does; Notifications cut too." (tools Queue) moves the queue's hover into one shared hover; whichever builds second keeps the band on queue rows, painted from that hover. "The queue is a folder of item files…" (tools Queue) moves this file into dev/queue/tools/; no shared code.
    Pinned: last (the maintainer, 2026-10-22: "move the polish to the bottom", then "yes" for this one)
    Confirmed: the maintainer, 2026-10-22: "B" (mockup dev/mockups/queue-hover/queue-hover.png).
    Queued: 2026-10-22 10:35

37. **An item the maintainer sends to the bottom is "Placed: last": it sorts after every other item, but its 3 days still count, so it never starves.** *(S · behaviour)*
    The maintainer, 2026-10-22: "I'd rather you not pin stuff to the bottom of the queue (any queue) but just move it there, so that if it stays too long our priority algo saves it from starvation."
    Why: runner/groom.py pin() reads "Pinned: last" as ("here", None): the item keeps its place (plain() leaves it out of the turns) and never takes the 72 h jump (JUMP), so it can wait forever. It is not even last: tools Queue 8, 9 and 10 (NOW's Pause and Session, the SETTINGS boxes, the lane headings) carry "Pinned: last" and sit 8th to 10th of 16. An item with no pin is sorted again by the turns at every sort, so moving it by hand does not last either.
    What you'll see: an item with "Placed: last (who, when, why)" sits at the bottom of its list, after the move-outs too; two such items keep the order they came in. Once its Queued: line is over 72 h old it goes right after the Pinned first items like any other ("waited 3 days: <title> goes next").
    Expected:
    - groom.py: a new LAST pattern, "Placed:\s*last"; "Pinned: last" reads the same (pin() never returns "here" for it). order(): Last items stay out of the turns and go after every other item, the "after" pins and the untagged ones included, in the order they came; a Last item that is overdue() joins the jumped list (oldest first) as a plain item does. groom.py turn: no turn change for a Last item (as for a pinned or 3-day one).
    - Once, in the build: the four "Pinned: last" lines in dev/work.md (Queue 8, 9, 10 and 16: NOW's Pause and Session, the SETTINGS boxes, the lane headings, the queue row hover band) become "Placed: last", their words kept. PR Watch's WORK.md has none today; check again at the build.
    - Docs say it: groom.py's docstring (the order paragraph), queue-add.py's docstring, dev/README.md's grooming paragraph, dev/work.md's intro ("an item placed by hand says …"), the groom session's prompt (runner/ts/groom.ts: "Placed: last" is kept as a maintainer line, like Pinned), dev/memory/queue-order.md (drop "until it ships, no new Pinned: last lines").
    Tests (first, seen failing), devboard/tests/test_groom.py: (1) a Last S · bug sorts after a Move-out: M item and after an untagged one; (2) a Last item queued 73 h ago goes right after the Pinned first items, a Last item queued 71 h ago stays last; (3) two Last items keep their order, whatever their size and kind; (4) "Pinned: last" sorts as "Placed: last"; (5) groom.py turn on a Last item leaves the turn as it was.
    Files: runner/groom.py, runner/queue-add.py, runner/ts/groom.ts, devboard/tests/test_groom.py, dev/README.md, dev/work.md, dev/memory/queue-order.md.
    Fits with: "The queue is a folder of item files…" (tools Queue 2) ports groom.py's order to one TypeScript module: whichever builds second keeps the Last placement in it. "A queued item that already shipped is dropped by a plain check…" (tools Queue 7) adds to groom.py's begin and note; no shared code with order().
    Confirmed: the maintainer, 2026-10-22: "I'd rather you not pin stuff to the bottom of the queue (any queue) but just move it there, so that if it stays too long our priority algo saves it from starvation."
    Queued: 2026-10-22 11:49

38. **TypeScript: the Python tests of the ship, stop, build loop and restart move to node tests.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 17. devboard/tests/test_shipping.py, test_shipdocs.py, test_stop.py, test_buildloop.py and test_restart.py (977 lines) run node on ship.ts, docs.ts, stop.ts, push.ts, buildloop.ts, restart.ts and control.ts from Python.
    Port: into runner/ts/tests/*.test.mjs, same cases and fakes.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same cases; the Python deleted in the same build, its line taken out of dev/python-left.txt. Nothing on screen changes.
    Files: the five test files (deleted), runner/ts/tests/ (new files), dev/python-left.txt.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
39. **TypeScript: the Python tests of the tools runner's TypeScript move to node tests (test_toolsrunner.py, test_runnerts.py).** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 16. These Python tests run node on runner/ts code from Python: about 900 lines; their tools-work cases moved earlier with tools-work.py.
    Port: the remaining cases of devboard/tests/test_toolsrunner.py (toolsloop.ts, toolsland.ts, toolsworld.mjs, screen.ts, session.ts) and test_runnerts.py (cli.mjs, commands.mjs) into runner/ts/tests/*.test.mjs, same cases and the same fakes (a fake claude and tmux first on PATH, temp folders).
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same cases; the Python deleted in the same build, its line taken out of dev/python-left.txt. Nothing on screen changes.
    Files: devboard/tests/test_toolsrunner.py, test_runnerts.py (deleted), runner/ts/tests/ (new files), dev/python-left.txt.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
40. **TypeScript: the last runner helpers go: park.py, screenguard.py, the two merge drivers and paths.py; tests-move.py, a one-off, is deleted.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 14. park.py (73 lines) beside runner/ts/park.ts; paths.py (61) beside reader/paths.ts and world.mjs; screenguard.py (64), the hook every runner session gets (screen.ts); ratchet-merge.py and changelog-merge.py (55), git merge drivers the ship sets (shipworld.mjs); tests-move.py (60) moved the tests items once (2026-10-21) and is done.
    Port: park.py into park.ts; screenguard.py into runner/ts/screenguard.mjs, given to claude the same way; the merge drivers into runner/ts/mergedrivers.mjs (the git config lines run node on them); paths.py goes in this build if nothing imports it any more (the kept pictures do not); else its line stays and the port that removes its last importer deletes it; tests-move.py deleted with its calls in buildloop.ts, buildworld.mjs and run-queue.sh (one-off, memory one-offs-cleaned-up).
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_screenguard.py, test_paths.py, test_testsmove.py (goes) and park's cases to node tests, same cases.
    Files: runner/park.py, screenguard.py, ratchet-merge.py, changelog-merge.py, paths.py, tests-move.py (deleted), runner/ts/park.ts, screen.ts, shipworld.mjs, buildloop.ts, buildworld.mjs, run-queue.sh, dev/python-left.txt, dev/README.md.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
41. **TypeScript: ship.py and its checks go: nextline, lookcheck, handcheck, namecheck, writingcheck and builddiff.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 13. Every app and bug build runs ship.py by path (runner/prompt.md, prompt-cloud-app.md; buildloop.ts), and ship.py runs six small Python checks (282 lines with builddiff.py) beside runner/ts/ship.ts, the ship itself.
    Port: ship.py and its checks into runner/ts/shipdocs.ts (the docs applied at push: --changelog, --remove, --in-progress) and runner/ts/shipchecks.ts (the untagged line, the 25-word sentence through the build's writing-std check.py, the mockup picture or "Nothing visible yet", cursor: pointer under dashboard/, a real word in a picture through realwords.ts, the build's added lines from git); nextline.py with it. Same refusals, same words, same exit codes. The prompts call run-queue.sh ship <worktree> …; test_bypath.py's rule (a script run by path is executable) moves to the node test of the prompts.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_ship.py, test_bypath.py, test_handcheck.py and test_lookmatch.py's lookcheck cases to node tests, same cases.
    Files: runner/ship.py, nextline.py, lookcheck.py, handcheck.py, namecheck.py, writingcheck.py, builddiff.py (deleted), runner/ts/shipdocs.ts, shipchecks.ts (new), buildloop.ts, inbox.ts, runner/prompt.md, prompt-cloud-app.md, dev/python-left.txt, dev/README.md.
    Fits with: queued "ship.py takes "No visible change" like "Nothing visible yet"" (S · bug) changes lookcheck.py: by the boy-scout port it builds lookcheck in TypeScript first; this item then keeps it.
    Needs first: "TypeScript: side-by-side.py, neutral.py, realwords.py and swifttool.py go" (namecheck reads realwords).
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
42. **TypeScript: side-by-side.py, neutral.py, realwords.py and swifttool.py go; the built-and-mockup picture and its real-words check are TypeScript.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 12. Every build that changes the look runs side-by-side.py by path (runner/prompt.md); ship.py's namecheck reads realwords.py. 509 lines.
    Port: into dev/pictures/sidebyside.ts, neutral.ts, realwords.ts, swifttool.ts, with a small headless Chrome launcher of their own in TypeScript (the same $CHROME, profile, mock keychain, 2x and 144 dpi, killed once the PNG is written). The same picture, the same names swapped, the same words found. runner/prompt.md and prompt-cloud-app.md call run-queue.sh side-by-side. Stay Python (kept, dev/python-left.txt): shoot.py, page-shots.py, panel-states.py, pagecss.py, mock.py and chrome.py, which drive the Python app or read its Python source.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_neutral.py, test_realwords.py and test_lookmatch.py's side-by-side cases to node tests, same cases; a picture drawn before and after the port is the same size and names the same files.
    Files: dev/pictures/side-by-side.py, neutral.py, realwords.py, swifttool.py (deleted), their .ts (new), runner/prompt.md, prompt-cloud-app.md, runner/namecheck.py (its call), dev/python-left.txt, dev/README.md.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
43. **TypeScript: docsweep.py goes; the docs sweep's record and the items it queues are TypeScript.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 11. The sweep is split today: its session in runner/ts/docsweep.ts, its record and items in docsweep.py (340 lines, 6 calls), read again by reader/docsweep.ts.
    Port: docsweep.py into runner/ts/docsweep.ts (or docsweeprecord.ts if docsweep.ts passes 300 lines): the record in state/docsweep.json, the items it queues through queueadd.ts. Callers: docsweepworld.mjs, docsweep.ts, queuemodel.ts, reader/docsweep.ts.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_docsweep.py (310 lines) and test_docsday.py to runner/ts/tests/docsweep.test.mjs, same cases.
    Files: runner/docsweep.py (deleted), runner/ts/docsweep.ts, docsweepworld.mjs, queuemodel.ts, devboard/hooks/reader/docsweep.ts, dev/python-left.txt, dev/README.md.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
44. **TypeScript: settings.py, tools-flight.py and health.py go; a runner's settings, the tools build's stage and the health check are TypeScript.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 10. settings.py (110 lines, 6 calls) lives twice: the board writes state/sessions.json with devboard/hooks/settings.ts, the runner reads it with settings.py. tools-flight.py (100) and health.py (102) have 4 calls each.
    Port: settings.py onto the board's settings.ts (one reader; session.ts, sessionworld.mjs, cloud.ts, cloudworld.mjs, buildworld.mjs, run-queue.sh call it); tools-flight.py into runner/ts/toolsflight.ts (toolsworld.mjs, toolsland.ts, stop.ts, stopworld.mjs; prompt-tools.md's "runner/tools-flight.py build …" line becomes run-queue.sh tools-flight); health.py into runner/ts/health.ts (commands.mjs, waits.ts, waitsworld.mjs, run-queue.sh). state/sessions.json, tools-flight.json and health.json keep their shape.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_settings.py, test_tools.py and health's cases to node tests, same cases.
    Files: runner/settings.py, tools-flight.py, health.py (deleted), runner/ts/toolsflight.ts, health.ts (new), devboard/hooks/settings.ts, the callers above, runner/prompt-tools.md, dev/work.md's intro, dev/python-left.txt, dev/README.md.
    Fits with: queued "A restart starts its wait again on the new files…" deletes settings.py's --load: whichever builds second drops it from the TypeScript.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
45. **A pin can name an item whose title has quotes in it.** *(S · bug)*
    Found by the groom, 2026-10-22: the move-out chain ("Move-out: reviews into a plugin, part 2" and "Move-out: the threads, the rest") is pinned ahead of the unpinned visible item ""Where it is" for a teammate's PR you review: Map › on its card and its Quiet row, the review's own states, its way lit." Rule (c) says: pin the chain's head right after it. No pin can name it: groom.py AFTER (:64) stops at the first quote, so the title's own quotes cut it short and order() finds no item.
    Expected: a "Pinned: (right) after "<title>"" whose title holds quotes finds its item. The anchor is the item whose bold title starts the text after the opening quote, the longest such title when several do. A note after the closing quote, such as "(re-pinned by the groom …: "…")", is not part of the title.
    The groom prompt (runner/ts/groom.ts:59) drops "AFTER takes a title without inner quotes: pick one".
    Tests first, each seen failing (runner/tests beside the groom order tests): an item pinned right after ""Where it is" for a teammate's PR you review" lands right after that item; one pinned after a plain title with a quoted note after it still lands after that title.
    Docs: none. Files: dev/runner/groom.py (AFTER, pin(), order()), dev/runner/ts/groom.ts.
    Queued: 2026-10-22 19:42

46. **TypeScript: errorwatch.py goes; the errors loop reads the app's new error records in TypeScript.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 9. errorwatch.py (253 lines) is run 7 times from errorsloop.ts, errorsworld.mjs, the board (state.ts, register.tsx, reader/errors.ts) and run-queue.sh.
    Port: errorwatch.py into runner/ts/errorwatch.ts on errorstore.ts: the new records, what became of each, the same output the errors loop and the Errors card read.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: the rest of devboard/tests/test_errorwatch.py (393 lines) to runner/ts/tests/errorwatch.test.mjs, same cases.
    Files: runner/errorwatch.py (deleted), runner/ts/errorwatch.ts (new), errorsloop.ts, errorsworld.mjs, devboard/hooks/state.ts, register.tsx, reader/errors.ts, run-queue.sh, dev/python-left.txt, dev/README.md.
    Needs first: "TypeScript: errorstore.py, cameback.py and requeued.py go" (errorwatch imports both).
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
47. **TypeScript: errorstore.py, cameback.py and requeued.py go; the error records and the requeued items have one TypeScript module each.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 8. requeued.py and devboard/hooks/reader/requeued.ts do the same job ("a change to one goes to the other"); errorstore.py's records are read by reader/errors.ts.
    Port: errorstore.py (239 lines) and cameback.py (81) into runner/ts/errorstore.ts, the record files and their shape unchanged; requeued.py goes, its callers use reader/requeued.ts. This comes before errorwatch.py's port, which imports both.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_errorwatch.py's errorstore and cameback cases to runner/ts/tests/errorstore.test.mjs; errorwatch.py keeps calling the records through node until the next item.
    Files: runner/errorstore.py, cameback.py, requeued.py (deleted), runner/ts/errorstore.ts (new), devboard/hooks/model.ts, reader/errors.ts, reader/requeued.ts, runner/errorwatch.py (its calls), dev/python-left.txt, dev/README.md.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
48. **TypeScript: live.py, endsession.py and follow.py go; a session's live lines, Sessions' End and the Session window are TypeScript.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 7. live.py (88 lines) is the runner's second most called Python: every Claude session the runner starts pipes through it (session.ts, sessionworld.mjs, restart.ts, watchdog.ts).
    Port: live.py into runner/ts/live.ts (the stream to one line per step, live.log, the answer file, the .sid file, the label); endsession.py into the board's sessionsio.ts (End and Clean up end a pid only while it is still that session); follow.py into runner/ts/follow.ts (the Ghostty window that follows a transcript). Callers: session.ts, sessionworld.mjs, restart.ts, watchdog.ts, devboard state.ts, register.tsx, sessionsio.ts.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_livemodel.py, test_endsession.py, test_follow.py to node tests, same cases.
    Files: runner/live.py, endsession.py, follow.py (deleted), runner/ts/live.ts, follow.ts (new), the callers above, dev/python-left.txt, dev/README.md.
    Fits with: queued "An In flight card sees its runner's plan session" names live.py's label: it then reads live.ts.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
49. **TypeScript: the usage gate runs on the board's own gate code; usage.py, budget.py, curve.py, pieces.py and workday.py are gone.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 6. The gate lives twice: usage.py --gate with budget.py, curve.py, pieces.py and workday.py (432 lines beside usage.py's ~400 gate lines), and the board's devboard/hooks/budget.ts, curve.ts, gate.ts, reader/gatemode.ts, which draw the same lines.
    Port: usage.py --gate (gate_points to wait_budget, pace, the --gate main branch) onto the board's budget.ts, curve.ts and gatemode.ts, the pieces and the work day with them, as one gate module the runner imports (dev/usage/gate.ts or the board's, whichever the runner can import; the board's tests cannot import from outside devboard/). Exit 2 to wait, the same lines in queue.log, state/gate.json, gate-pieces.json, gate-held.json and usage-workday.json unchanged. usage.py is deleted. Callers: session.ts, gateask.mjs, pass.ts, waitsworld.mjs, buildworld.mjs, run-queue.sh.
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_usagegate.py (574 lines), test_usageauto.py, test_usagecurve.py and the rest of usagekit.py to devboard/tests/*.test.ts, same cases; the shared curve fixture (curvecases.ts) stays the one fixture.
    Files: dev/usage/usage.py, budget.py, curve.py, pieces.py, workday.py (deleted), the gate module, devboard/hooks/budget.ts, curve.ts, gate.ts, reader/gatemode.ts, the callers above, dev/python-left.txt, dev/README.md.
    Fits with: queued ""Builds may use" has five choices, not eight" then changes the one gate module.
    Needs first: "TypeScript: usage.py's report and log readers go" (this one deletes usage.py).
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24
50. **TypeScript: usage.py's report and log readers go, with builds.py, buildcost.py, tenths.py and limit-alert.py.** *(M · feature)*
    DECISIONS "The dev side is TypeScript…" (63f4a1cf); dev/specs/ts-migration.md item 5. usage.py (864 lines) is the most called Python in dev/: 24 calls from the runner, the board, run-queue.sh and setup.sh, the get-usage skill and a hook in .claude/settings.local.json.
    Port: usage.py's reading half into dev/usage/usage.ts (beside the board's readers): units, replies, load_all, session_rows, who, the live reading (fetch, live, refill, calibrate, tenths), the default report, --session, --since, --series; builds.py, buildcost.py, tenths.py and limit-alert.py with it. The gate's half (--gate and its helpers) stays in usage.py until the next item, which imports nothing from here: it reads usage.ts through node until it moves too. Callers: session.ts, sessionworld.mjs, pass.ts, buildworld.mjs, toolsworld.mjs, reader/shares.ts, reader/buildcosts.ts, usagemodel.ts, run-queue.sh, setup.sh (the hook line it writes), and the get-usage skill (edited in ~/.claude/skills: memory skills-edited-elsewhere; bring it into the repo first).
    The rule for every port (dev/specs/ts-migration.md): the simplest port that keeps behaviour, no new feature, no redesign; the same arguments, output, exit codes and files; the Python deleted in the same build, its line taken out of dev/python-left.txt; its tests moved to node tests with the same cases (runner/ts/tests/*.test.mjs, or devboard/tests/*.test.ts for board code). A caller that runs a script by path (a hook, a skill, a build prompt) calls run-queue.sh <part> or node runner/ts/cli.mjs <part> (runner/ts/parts.mjs). Nothing on screen changes.
    Tests: devboard/tests/test_usagetenths.py, test_buildcost.py, test_usage_session.py and usagekit.py's readers to devboard/tests/*.test.ts, same cases.
    Files: dev/usage/usage.py (its reading half), builds.py, buildcost.py, tenths.py, limit-alert.py (deleted), dev/usage/usage.ts (new), the callers above, dev/python-left.txt, dev/README.md.
    Fits with: queued "The usage report counts a session's workflows and agents under it", "usage.py's series…" follow-ups and "On a calm week the Usage card is a folded card" then change usage.ts, not usage.py.
    Confirmed: the maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache", and yes to what you'll see: no .py left in dev/ but the named exceptions, one TypeScript module per job, nothing changes on screen.
    Queued: 2026-10-22 23:24

## Waiting for the maintainer

Nothing waits.

## Done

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
