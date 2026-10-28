# The dev side's move to TypeScript, finished

The maintainer, 2026-10-22: "let's finish the migrations it's giving me a headache"; then "how about the boyscout rule,
why don't the new queue items implement in the new language from the beginning?". DECISIONS "The dev side is
TypeScript; PR Watch stays Python. New dev work is TypeScript from the start." (63f4a1cf). PR Watch itself (`bin/`,
`dashboard/`, `skills/`) is not touched.

What you'll see (agreed; since 2026-10-22 reached file by file, see the end):
1. No .py left in `dev/` but the exceptions below, each with its why.
2. One TypeScript module per job; nothing exists twice; the runner never shells out to Python.
3. Nothing changes on screen.

## Count, 2026-10-22

Tracked under `dev/` on main: 120 .py files, 15,850 lines (60 test files, 9,133 lines; 60 scripts, 6,717 lines). The
tools runner's "queue is a folder, part 2" adds 5 more (queuedir.py, queue-migrate.py and their tests, about 760
lines). `dev/mockups/` holds 32 more .py (4,882 lines) but is git-ignored (local mockup scratch): out of scope, and the
ratchet counts only files git sees (`git ls-files --cached --others --exclude-standard`).

## Kept: Python is the only way

| File | Why |
|---|---|
| pictures/shoot.py, page-shots.py, panel-states.py | Drive the Python app itself: import its `tests/sandbox.py` (temp HOME, fake gh) and `tests/browser.py` |
| pictures/pagecss.py | Reads `dashboard/pages.py`'s Python source (ast) to build the page's styles as the server does |
| pictures/mock.py, chrome.py | mock.py is built on pagecss.py; chrome.py is its headless Chrome |
| devboard/tests/headless.py, test_contrast.py, test_mock.py | Test the above through the app's `tests/browser.py` |

9 files. `devboard/check.sh`'s readers part then runs only these tests.

Deleted by item 1 (the maintainer, 2026-10-22: yes): `old/findings-to-channel.py` (a stopgap until "Send to channel",
shipped) and `examples/example_body.py` (one hand-made example); nothing calls either.

## Scripts

Calls: lines in the runner's and board's TypeScript and bash (not tests, not comments) that run it. Twin: TypeScript
that already does the same job.

| File | Lines | Job | Calls | Twin | Item |
|---|---|---|---|---|---|
| runner/groom.py | 364 | The queue's order, turns, grooming record | 15 | reader/order.ts (order), groom.ts (session) | 2 |
| runner/records.py | 61 | Saved records for groom and docsweep | py only | | 2 |
| runner/gitstamp.py | 45 | Queued: line from git | groom.py | | 2 |
| runner/queuedir.py (part 2) | 280 | dev/queue/ worktree: ensure, sync, done, remove, replace | 7 | queuedir.ts (pick only) | 3 |
| runner/queue-migrate.py (part 2) | 123 | Lists to files, once per lane | 2 | | 3 |
| runner/queue-add.py | 190 | Adds an item at its place | 13 | | 4 |
| runner/stringscrub.py | 39 | Scrubs personal strings from an item | py only | | 4 |
| runner/tools-work.py | 189 | work.md as the tools runner changes it | 2 | | 4 |
| runner/inbox-apply.py | 117 | Inbox into the lists | 5 | | part 4 deletes |
| runner/queuefile.py | 263 | WORK.md's lists | py only | reader/items.ts | part 4 deletes |
| runner/queue-insert.py, queue-remove.py | 36 | Edit the lists | py only | | part 4 deletes |
| runner/workmd-merge.py | 42 | Merge driver for WORK.md's lists | 1 | | gone 2026-10-27 (queue folder part 2) |
| runner/queue-order.py | 36 | Reorders the Queue by hand | 0 | | part 4 deletes |
| usage/usage.py (report, logs, live) | ~450 | Usage report, --session, --since, --series, live reading | 24 (all of usage.py) | reader/usage.ts (reads its output) | 5 |
| usage/builds.py, buildcost.py, tenths.py, limit-alert.py | 189 | Builds' own use, a build's cost, tenths, the limit notice | 3 | | 5 |
| usage/usage.py (--gate) | ~400 | The usage gate | (above) | hooks/gate.ts, gatemode.ts | 6 |
| usage/budget.py, curve.py, pieces.py, workday.py | 432 | The gate's modes and lines | 7 | hooks/budget.ts, curve.ts | 6 |
| runner/live.py | 88 | A session's stream to one line per step | 10 | | 7 |
| runner/endsession.py | 99 | Sessions' End and Clean up | 1 | | 7 |
| runner/follow.py | 183 | Follows a session in Ghostty | 1 | | 7 |
| runner/errorstore.py | 239 | Error records | 3 | reader/errors.ts (reads) | 8 |
| runner/cameback.py | 81 | An error that came back | py only | | 8 |
| runner/requeued.py | 66 | Requeued items | 1 | reader/requeued.ts (same job) | 8 |
| runner/errorwatch.py | 253 | The app's new errors for triage | 7 | | 9 |
| runner/settings.py | 110 | A runner's session settings | 6 | hooks/settings.ts | 10 |
| runner/tools-flight.py | 100 | The tools build's stage | 4 | | 10 |
| runner/health.py | 102 | Can the runners work | 4 | | 10 |
| runner/docsweep.py | 340 | The docs sweep's record and items | 6 | docsweep.ts (session), reader/docsweep.ts | 11 |
| pictures/side-by-side.py, neutral.py, realwords.py, swifttool.py | 509 | The built-vs-mockup picture and its word checks | build sessions | | 12 |
| runner/ship.py | 110 | Applies an item's docs at push | 1 + build sessions | ship.ts (the ship) | 13 |
| runner/nextline.py, lookcheck.py, handcheck.py, namecheck.py, writingcheck.py, builddiff.py | 282 | ship.py's checks | ship.py | | 13 |
| runner/park.py | 73 | Parks an item | 1 | park.ts | 14 |
| runner/screenguard.py | 64 | Hook: no window on the screen | 1 | | 14 |
| runner/ratchet-merge.py, changelog-merge.py | 55 | Merge drivers | 2 | | 14 |
| runner/paths.py | 61 | Folders for the Python parts | py only | reader/paths.ts, world.mjs | 14 |
| runner/tests-move.py | 60 | Tests items to the tests queue, once | 2 | | 14 (one-off: delete) |
| hooks/session-size-reminder.py, resume-after-clear.py | 161 | The dev session's hooks | settings, setup.sh | | 15 |
| board/progress.py | 28 | /progress hands off to progress.mjs | progress skill | devboard/progress.mjs | 15 |

## Tests

Each script's tests move with its item; test_order_parity.py goes with groom.py (item 2); part 4 of the queue folder deletes test_inboxapply_scrub.py, test_items.py and test_workmd_merge.py with their scripts. Python tests of TypeScript code (they run node from Python):

| Files | Lines | Item |
|---|---|---|
| test_toolsrunner.py (its TypeScript cases), test_runnerts.py | ~900 | 16 |
| test_shipping.py, test_shipdocs.py, test_stop.py, test_buildloop.py, test_restart.py | 977 | 17 |
| test_session.py, test_testsjob.py, test_bugitems.py, test_errorsloop.py, test_cardfold.py, test_jsxname.py, test_park_tests.py, test_strings.py | 724 | 18 |
| test_check.py, test_promptskills.py, test_cleanup.py, cleanup.py, test_setup.py, wordskit.py | 727 | 19 |

## Items, in order

Built by the tools runner; each ports one job, deletes the Python, keeps behaviour, moves its tests to
`runner/ts/tests/*.test.mjs` or `devboard/tests/*.test.ts`. A script the hooks, skills or build sessions call by path
is called through `run-queue.sh <part>` (the one entry hooks and skills call) or `node runner/ts/cli.mjs <part>`.

1. No new Python in dev/: the ratchet, the boy-scout port, items written in TypeScript (S)
2. groom.py (M) · 3. queuedir.py, queue-migrate.py (M) · 4. queue-add.py, tools-work.py (M)
   — then "The queue is a folder of item files", parts 3 and 4 (part 4 deletes inbox-apply, queuefile, queue-insert,
   queue-remove, workmd-merge, queue-order). Done in "list-era code goes", part 1: inbox-apply, queue-insert and
   queue-remove are deleted, queue-migrate became inbox-take, queuefile is cut to an item's text helpers
5. usage: report and readers (M) · 6. usage: the gate (M) · 7. sessions: live, endsession, follow (M)
8. errors: errorstore, cameback, requeued (M) · 9. errorwatch (M) · 10. settings, tools-flight, health (M)
11. docsweep (M) · 12. the pictures' checks (M) · 13. ship.py and its checks (M) · 14. the last runner helpers (M)
15. the dev session's hooks and /progress (S) · 16–19. Python tests of TypeScript code (M each)

Queued now: only items 1 to 4, then the queue folder's parts 3 and 4. Items 5 to 19 are not queued (dropped
2026-10-22, DECISIONS "PR Watch is a pet project: keep the process light", rule 3): each file moves when a build
touches it, by the ratchet (dev/python-left.txt only shrinks) and the boy-scout port of item 1. The tables above stay
as the map of what is left.
