# The support bundle has the app's dashboard log; the app says why it could not start

From the error-handling audit of 2026-10-01 (the maintainer: "is everything monitored, observable and error handled in code?"), each path read end to end.
- bin/prwatch.py ~1637 collects <state_dir>/dashboard.out, but the app writes the dashboard's output to
  ~/Library/Logs/PR Watch/dashboard.log (PRWatch.swift ~186): a page request that crashes (`do_GET` has no try,
  server.py ~3063) leaves its error only there, and an app user's bug report has none of it.
- PRWatch.swift ~229: Open at Login registration fails silently. bin/release.sh ~159: a failed `gh release create` is
  not reported (the DMG steps are).

Build: the bundle takes the app's dashboard.log too; `do_GET` answers a 500 and reports instead of dying in the
thread; a failed login-item registration is reported (warning, with "System Settings → General → Login Items"); a
failed release create is reported like the DMG steps. Tests: the bundle lists the app log; a GET that raises returns
500 and one record.
