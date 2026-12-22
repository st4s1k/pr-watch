---
name: no-network-is-a-pause-not-errors
date: 2026-10-06
section: product
state: in force
---

# No network is a pause, not errors.

The first failure of a check that can't reach GitHub pauses PR Watch. Such a
failure is a timeout, DNS, a refused or reset connection, or an HTML page where JSON was due. Claude's servers not
answering a failed login check pause it too. Checks, reviews, rebases, Auto-fix sends and the update check wait. The
update check's failure alone pauses nothing, because the releases' host need not be a repo's. One line says it:
"Paused · can't reach GitHub since 12:36". It is one info record per place, never a notification; no other failure
that means the network is written while paused. The health check asks every 30 s. Green (GitHub, and Claude's servers
while it waits for them) ends the pause, closes those records and starts a check at once. A review the drop cut off is
paused as Pause pauses one and goes on first, in its own session. Its lock on others' PRs says "paused: no network".
Time the Mac sleeps or PR Watch is paused does not count toward a review's time limit. There is no Pause button, and
Manual stays the only off switch. This extends the two rules above, and their record is now the pause's one record.
What shows and the record wait until the pause is a minute old (from its "since"). This holds for the header line, the
amber banner and the cover. It holds too for the menu-bar panel's line and icon, Health's lines and the info record in
Errors. A drop under a minute shows nothing and leaves only its actions.log lines; the pause itself still begins at
the first failure. A fix session's push, reply posts or description edit that fails on the network says so
(`net-failed`), sets no wait mark. It is told once to finish it when the health check is green (2026-10-27, six fixes
unpushed all night). Then (2026-11-14 12:01): with no network the words are "Can't reach GitHub · VPN?", with "since
12:36" at the end. They replace "Paused · can't reach GitHub since 12:36" above. Why: the code and the accepted panel
already say it so. The maintainer approved the picks for [app-ux-3]. Why: on 2026-10-06, the maintainer asked to treat connection loss as a pause to avoid error floods. They asked to resume on green healthcheck, finish non-Claude steps, and handle Mac sleep. errors.log after a few VPN drops
held 1666 "Can't reach" hits and one record per repo and path. On 2026-10-15, short 37 s and 45 s VPN drops flashed alerts right when opening the laptop. The maintainer approved showing "Can't reach GitHub" only after a one-minute drop. A shorter one shows nothing.
Then (2026-11-14 20:05): with no network the grey cover sits on the PR cards only. The Review queue stays live, so
its Pause and the running card's Stop can be pressed. The running card gets Pause beside Stop. While the cover
stands, Pause is on the queue row. Why: those buttons are PR Watch's own and need no GitHub. The maintainer picked
this as drawn in [app-ux-7] (`dev/topics/images/app-ux-fixes-mockup.png`).
Then (2026-11-28): a session that stops on Claude's own error, "Can't reach the API server", gets one "go on". It is
sent once Claude's servers answer. A second stop in a row sends none, and its PR leaves Fixing for Your call: "waits for
the network". The PR goes back to Fixing when the session works again. A turn that ends on anything else resets the
count. Why: on 2026-11-24 the API-8150 fix session sat idle about 80 minutes after two such stops (ENOTFOUND).
Then (2026-12-09): a fix session that stops on PR Watch's own error is kept, not closed. Such an error is a `prw` word
that fails, as when a newer build moved the database on. Its PR waits in Your call with "waits for PR Watch's fix".
When PR Watch's checks pass again, the PR goes back to Fixing and the session gets "go on". It gets at most one "go on"
in 30 awake minutes. "on it" counts from the session's start when that is later than its read. Why: on 2026-12-09 the
watch closed three fix sessions for such an error. Each waited two to three hours for the maintainer's press, and the
card said "on it 3 h". Dev chat pick, a bug with one fix (topic fix-session-manual).
Then (2026-12-17, topic read-cards): the app pauses only when every watched server is away. When one of several servers
is away, checks run as normal. That server's repos keep their last cards with their age, and the amber banner names it.
Dev chat pick, a bug with one fix.
Then (2026-12-22): time PR Watch is not running does not count either, whatever ended it: a Quit, a crash or a Mac
that was shut down. It counts from the app's last look, which the app writes down every minute, to its next start.
Why: a session that waited for the plan's reset was closed as idle too long when the app was opened more than 30
minutes after the reset.
