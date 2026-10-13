# PR Watch pauses by itself while it can't reach GitHub or Claude, and goes on when the health check is green

The maintainer, 2026-10-06: "if connection disappears assume it's paused, to avoid a multitude of errors", "when
connection reappears resume", "make everything everywhere graceful, pr-watch & devboard I mean", "resumed
automatically if healthcheck is green", "you can't operate with agents while there's no internet", "but operations
that don't require claude let them finish". Confirmed: "yes go" (2026-10-06) to:

- You'll see: one line, "Paused · can't reach GitHub since 12:36". No new errors, no notifications.
- By itself: checks, reviews, rebases and the update check wait. A review cut off by the drop goes back in the
  queue. When the network is back, PR Watch checks at once and the reviews go on. The errors from the drop close
  themselves.
- Stays: real errors with the network up (a 404, a login) show as today. PR Watch gets no Pause button; Manual stays
  the only off switch. The dashboard and everything already on screen keep working.

The dev board and the runner got the same on 2026-10-06 (pr-watch-tools 967a299: `runner/health.py`, run-queue.sh
`ready`); this item is PR Watch's own side.

## Why

errors.log on 2026-10-06 after a few VPN drops: the folded "Can't reach github.example.com" record (1666 hits) and,
beside it, one record per repo for each path that does not fold: "<repo>: GitHub read failed: … i/o timeout",
"<repo> block failed: cannot tell who gh is logged in as … timed out", "<repo> watch failed: … TLS handshake
timeout", "<repo>: auto-rebase failed: gh pr list: timed out after 60 s", "auth PR 208: reviewing lock not dismissed:
… error connecting", "<repo> block failed: invalid character '<'" (an HTML page from the VPN or a captive portal, 13
each, severity error), "Update check failed: could not read the releases" (12), and "Background reviews not started:
Claude Code is not logged in" (severity error: the CLI says "not logged in" when it can't reach Claude).

## Spec

- **Health check** (one module, e.g. bin/health.py or in prwatch.py beside `network_failure`): green when all three
  answer: GitHub (each configured host: `gh api user --hostname <host>`, as Health's logins already do), Claude's
  servers (any HTTP answer from https://api.anthropic.com/ in 10 s), Claude Code's login (`claude auth status`
  loggedIn; slow is not logged out, as bin/claudelogin.py already says). Its result goes in health.json beside
  what is there: `paused: {since, waiting_for: [...]}` or null.
- **Paused**: the first network failure of a check (`failure_kind` offline: timeout, refused, DNS, reset, TLS
  handshake, an HTML answer where JSON was due) or a red health check sets paused. While paused: no GitHub call
  starts from the watcher, the review queue, auto-rebase, lock dismissals, channel reads or the update check; no
  Claude session starts (background reviews, private reviews, Auto-fix sends). Nothing of these writes to
  errors.log or notifies. Each one waits: its next run is after the pause. A Claude session the drop cut off (its
  last words match the runner's `offline()` patterns: "can't reach the api", ENOTFOUND, ECONNRESET, ETIMEDOUT,
  "not logged in" during a pause) goes back to the queue's top and goes on in the same session (`claude --resume`,
  or its tmux window gets "continue") when green; its time limit does not count the pause. On others' PRs its
  "reviewing" lock stays with "paused: no network", so nothing merges half-reviewed.
- **Sleep** (the maintainer, 2026-10-06: "what if mac goes to sleep"): time the Mac sleeps does not count toward a
  review's time limit (bin/background.py checks `startedAt + limit` by the wall clock, so a review the lid closed
  on is stopped "over its 30 min limit" at wake and tried again; count only awake, unpaused time, e.g. from the
  clock that does not run in sleep, CLOCK_UPTIME_RAW, or by subtracting the gaps the timer's beat sees). At wake the
  network may take seconds to come back: the first failures are the pause, not errors.
- **Goes on**: while paused, the health check runs every 30 s (not more: it costs one gh call). Green: paused is
  cleared, a check starts at once (as Check now), the queue goes on. Work that needs neither GitHub nor Claude never
  waits (the dashboard, reading local files, the phone page on the same Wi-Fi).
- **One line**: the chip, the panel and the dashboard's Health say "Paused · can't reach GitHub since 12:36" (or
  "can't reach Claude", or both: "can't reach GitHub and Claude"); the hint stays "check the VPN or the network".
  The menu-bar icon shows paused dimmed, as Manual does. One errors.log record for the whole pause (the folded
  "Can't reach" record, its count no longer climbing per call: one per pause), info severity, never a notification;
  it closes when green. Records of a failure kind "offline" that other paths raised during the pause are not written.
- **Stays**: a 4xx, a GraphQL error, a wrong login, a bad answer with the network up show as today. Manual is still
  the only off switch the user has (DECISIONS "One way to stop the automatic checks: Manual. Pause is gone."): this
  pause is never set by hand and has no button. Critical errors with the network up still notify.
- DECISIONS: "No network is a pause, not errors", with the maintainer's words; it extends "A Mac that cannot reach
  GitHub says 'Can't reach'" and "A check gives up on a host at its first network failure" (their texts follow).
- The tour (the chip, Health) and docs (Errors, Health, Reviews) follow.

## Tests

- A check whose first call times out sets paused; the other repos' calls are not made; errors.log gets one record,
  info, no notification.
- While paused: a due check, a queued review, auto-rebase, a lock dismissal and the update check start nothing and
  write nothing.
- An HTML answer (invalid character '<') and "Claude Code is not logged in" during a pause are the pause, not errors.
- Green again: paused cleared, one check starts at once, the review queue starts the next review, the record closes.
- A review session cut off by the drop goes back to the top and goes on in the same session; its time limit counts
  without the pause; its lock on others' PRs says "paused: no network" and stays.
- With the network up, a 404 and a GraphQL error are reported as today.
- A review whose Mac slept 2 h mid-pass is not stopped for its time limit at wake; its awake minutes count.
