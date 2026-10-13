# A broken config.json never takes the dashboard down

From the error-handling audit of 2026-10-01 (the maintainer: "is everything monitored, observable and error handled in code?"), each path read end to end.
- dashboard/server.py ~2893, ~1260, ~1382, ~278 call `prwatch.load()`, which catches only OSError (prwatch.py ~259):
  one typo in config.json and the page loads nothing; a restarted server dies at start and the app's alert shows only
  "Traceback (most recent call last):" (PRWatch.swift: first output line); uninstall.sh ~27 stops before stopping
  anything.

Build: those places read the config with the tolerant reader (`settings_now()` or a `load` that turns a parse error
into a reported critical record "config.json does not parse: line 12: …" and the defaults); the page shows that
problem at the top with "Open Settings" and "Undo last save"; uninstall.sh goes on without the config (it knows its
own paths); the app's alert shows the last line of the output, not the first. Tests: a config with a stray comma: the
server starts, the page shows the problem, Undo last save restores; uninstall with a broken config stops everything.
