# Can't reach GitHub, never "Stopped": a check gives up on a host at once

The maintainer: "what is happening to the watcher, why is it stopped?" (2026-09-30, VPN off after the Mac woke).
The watcher was running (launchd: running, one run), but every gh call to github.example.com waited ~2 min for its
timeout (actions.log: "api watch failed: subprocess.TimeoutExpired ... gh pr list", "block failed ... timed
out"); 5 repos × watch + block made one check take 20+ min, health.json was not written, and the chip said red
"Stopped · No check for N min" (dashboard/server.py, the `late > 300` rule).

Fix:
- Per check and host: the first call that fails on the network (timeout, connection refused, DNS, "error
  connecting to") marks the host unreachable for the rest of that check; every later call to that host in the same
  check is skipped at once with the same error (no wait, no retries). The next check tries again.
- Each repo step writes its result to health.json as it goes (not only at the end of the check), so the page knows
  a check is running and what it met.
- The chip: "Stopped" only when the watcher is not loaded or not running (launchd), or when no check has even
  started for 5 min past the interval. A check that runs long says amber "checking… slow: can't reach
  github.example.com" (or the existing "Can't reach … · VPN or network?" once all repos failed on the network).
- The first network failure's timeout for a quick host probe: at most 10 s (gh api rate_limit or the first repo
  call with a 10 s limit), so a check with the VPN off ends in about 10 s.
- Tests (fake gh that hangs past its timeout, injectable clock): 5 repos, host down → one wait, the rest skipped,
  the check ends quickly; health written per repo; the chip says Can't reach, not Stopped; a watcher really
  unloaded still says Stopped; a host that answers again at the next check → OK.
