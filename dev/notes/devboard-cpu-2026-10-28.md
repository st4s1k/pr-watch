# The dev board's CPU, 2026-10-28

## Before (measured at the build)
- The dev session (`claude --continue`, pid 94713, up 4 days, 850 MB): 37.8 % CPU in `ps` (120 % at planning). Chat was
  idle. The runners' tests were running on the Mac, so the load was high.
- One read of queue.log (10 MB): `tail -c 4000000` 177 ms, split 7 ms, 21,610 lines. Every 5 s: about 3.5 % of a
  core for this alone. So cut 2d is in (the big log is read again only when its size or time changed).
- Drawing: one `ui.render` per read, and the laid key compares `board.data` by identity, a new object each read: the
  board was laid out again every 5 s.
- Timers: each `session.start` added one frame timer and two read timers. 20 starts gave 160 frames a second
  instead of 8 (`tests/light.test.ts`, seen failing first).

## Cuts
1. One frame timer and one set of read timers, whatever starts them (`hooks/motion.ts`, `hooks/readloop.ts`).
2. A read the same as the last one keeps the old data and draws nothing (`hooks/readloop.ts`).
3. Git answers kept until the repo's HEAD or refs change, at most 10 minutes (`hooks/reader/gitkept.ts`).
4. The big log's lines kept while its size and time are the same (`hooks/reader/io.ts`).

Kept as it was: the status line is set on every read (a press or a close sets it too, so a kept copy could go stale);
the live time on the top line still redraws once a minute.

## After
- Not measured here: the live board loads the new version at the runners' restart, and the maintainer's session keeps
  its old process until a new session opens. Only a new session shows the cost from zero.
- 20 reloads live are not run (the maintainer's session): the "20 starts" tests stand for them.
- Left for later, not done: the once-a-minute `git fetch`, ps/lsof/tmux per read, the 30 s closed reads.
