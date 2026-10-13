# The page says why it is grey: an overlay with a spinner and a line

The maintainer: "why is the app grayed out sometimes ... nothing says anything is wrong" (screenshot: every card grey,
the chip "OK · 2 min ago · data from 17:39"), then "want some kind of overlay spinner with something written for
clarity". Cause, measured 2026-09-30: the dashboard reads GitHub once at a time (refresh(), one fetch) and a read of
the 5 repos takes ~40 s; right after the app's update restart (17:39) a read took over 2 min, past STALE_SECONDS
(120), so dataStale() greyed the cards with only "data from 17:39" in small print.

Fix:
- While the data is past its limit, the cards area (the PR bands; not the header, controls or Settings, which stay
  usable) gets an overlay: a spinner and one plain line saying why, by case:
  - a read is running: "Reading GitHub… last read 17:39 (2 min ago)"; after 60 s more: "…GitHub is slow to answer";
  - the last read failed: its reason in plain words ("Can't reach github.example.com · VPN or network?") and
    "trying again in 20 s", no spinner, a Retry button;
  - the page lost its server: "The dashboard is restarting…" (spinner) or, after 30 s, "The dashboard stopped" with
    Open the log;
  - just started (no data yet): "Reading GitHub for the first time…".
  The cards stay visible under it (dimmed as today), so nothing jumps. It disappears the moment fresh data comes.
- The server reports whether a read is running and since when (status: "reading": {since}) and the last read's
  error, so the page can tell the cases apart.
- Faster reads: the repos are read side by side (a small pool, e.g. 3), so a normal read is ~15 s, not ~40 s.
- Every theme and phone width; contrast scan passes. Tests: each case's line (server answers crafted: reading since
  3 min, failed with an offline error, server down), the overlay only over the cards, gone on fresh data; the repos
  read in parallel (fake gh with a delay: total time about one repo's, not five).
