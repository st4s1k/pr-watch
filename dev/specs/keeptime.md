# The review timer never dies silently

From the error-handling audit of 2026-10-01 (the maintainer: "is everything monitored, observable and error handled in code?"), each path read end to end.
- bin/background.py ~1303: `keep_time` has no try; `settle` catches only broken records (~1137), and `tmux()`
  raises after 30 s (~285). One hung tmux call kills the timer; only a watcher check starts it again, and in Manual,
  Pause or after hours none comes: a hung pass then runs past its time limit and its lock blocks the merge. The error
  leaves with the timer's tmux window.

Build: each beat in a try: an error is reported (source "background reviews", with the step) and the loop goes on; the
dashboard's health check notices a timer missing while sessions exist and starts it again (and says so). Tests: a
beat whose tmux call raises is reported and the next beat runs; a killed timer with a live session is restarted by
the health check.
