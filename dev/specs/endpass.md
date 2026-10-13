# A review's end never fails in silence

From the error-handling audit of 2026-10-01 (the maintainer: "is everything monitored, observable and error handled in code?"), each path read end to end.
- bin/watch-prs.py ~846: `end_pass` prints each failed step in the session's tmux window only, never
  `prwatch.report()`, then still marks and releases the PR (~935). A 502 on the lock's dismissal leaves the "reviewing"
  change request blocking the merge with no retry and nothing in Errors or a notification; a failed approval (auto
  approve) leaves the card at "Nothing new since your last look".

Build: every failed step of end-pass (lock not dismissed, verdict or approval not posted, note not posted, mark or
release failed) reports one record (severity error; a lock left blocking the merge: critical) with the PR's link and
a fix hint that works ("Dismiss the lock: Stop on its card", or the retry the step allows); a lock left behind is
tried once more at the next watcher check (as a network failure is: never a second post of something that may have
landed). Tests (fake gh): a failed dismissal reports critical and is retried once; a failed approval reports; a clean
end reports nothing.
