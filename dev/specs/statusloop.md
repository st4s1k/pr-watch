# The review's status loop survives a blip and ends with its session

From the error-handling audit of 2026-10-01 (the maintainer: "is everything monitored, observable and error handled in code?"), each path read end to end.
- bin/review-status.py ~720: `pr_open()` reads any failed gh call (empty answer) as "not open" and the loop ends:
  after one Wi-Fi blip the lock stays at "Updated 14:03" and the finished table marks later steps "skipped".
- bin/review-status.py ~675: the loop runs while its status file exists, with no end of its own: a pass run by hand
  whose Claude session closes mid-pass keeps refreshing the lock (the PR blocked, its card a healthy review, updates
  waiting on "a review is running") until the author pushes.

Build: the loop stops only on CLOSED or MERGED (an empty answer: try again at the next beat, a report after 3 in a
row); it ends by itself, reports and takes its lock off as Stop does, once its session's log has not grown for
`auto_review.time_limit` (or the status file is older than that). Tests: one failed read does not end it; three
report; a dead session's loop ends and releases.
