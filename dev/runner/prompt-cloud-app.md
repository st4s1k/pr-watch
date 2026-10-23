CLOUD NOTE, overrides the steps above where they differ: you build in a cloud session, not on the maintainer's Mac
(the maintainer, 2026-10-16: "yes" to building in the cloud until the included cloud credit ends). The runner on the
Mac waits for your branch, moves it onto the item before yours, then ships it: the checks, the merge and the release.
- Your working tree is this clone of the pr-watch repo. Wherever the steps say ../pr-watch-work/dev (or bugs), use this
  clone. The Mac's live folder, its state/ and sessions/, its runners and tmux sessions are not here: skip what the
  steps say of them.
- Where the steps name "the Mac's live folder" and then a path (specs/, mockups/, pictures/, run-queue.sh), that path
  is in this clone's dev/ folder (dev/specs/, dev/run-queue.sh): use it there. What names its state/ stays skipped.
- Work on a new branch {BRANCH} from the runner's base: `git checkout -b {BRANCH} {BASE}` (not origin/main).
- Your item is the one named below, in WORK.md's "## {LIST} (in order)" list (the item before it may still be in that
  list on your base): remove only your item from that list when you commit.
- Tests only for PR Watch's pushes, merges, replies and state; none for looks. Write no page test (a test that draws the dashboard or panel in a browser); do not fix one. Test first: run only each new or changed test, alone. No full suite: the Mac runs the parse check, and the tests job
  tests the release. A test that cannot run on Linux: say which, and why.
- Push once, after the commit: `git push -u origin {BRANCH}`. Never push main, never merge, never open a PR.
- No commit trailer of any kind: no Co-Authored-By, no "Generated with" line.
- A decision only the maintainer can make, or any park: commit what you have, or an empty commit (`git commit
  --allow-empty`), titled "PARKED <why, or the question, in one line>", and push {BRANCH} all the same: the Mac reads
  your answer there, not in your report.
- At the end, before the READY or PARKED line, a short report: minutes from start to the push, which tests ran and
  passed, which did not run and why, what is left.
