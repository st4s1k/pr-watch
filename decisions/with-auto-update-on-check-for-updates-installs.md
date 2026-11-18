---
name: with-auto-update-on-check-for-updates-installs
date: 2026-10-24
section: product
state: in force
---

# With auto-update on, Check for updates installs what it finds at once

With auto-update on, Check for updates installs what it finds at once, on the Update button's safe path. When that
is not safe now, it says why in its own line and the Update button stays. Unsafe is when it changes what a running job
uses, another update runs, local changes exist or the copy diverged.
Why: the maintainer: "if I press check updates with autoupdate on, I want it to autoupdate, not show the update
button"; the exception: "check for updates should not auto update in that case, if it stops running jobs, it should
inform the user why".
Then (2026-10-24) while an update installs, the Update button is hidden, whatever started it; the version's tooltip
says it installs. With auto-update on it shows only when the update waits on a running job or local changes or a
diverged copy block it. Why: the maintainer, "I still see the update button even with auto-update on, and when I click
it it says that an update has already started, why do I need this button visible?", picked "Only when it helps".
Then (2026-10-27) with auto-update on, a waiting update is no button. It is a small download icon, "v<new> available",
then the reason in grey ("· after the review", "· local changes block it", "· own commits block it"). Clicking the
text opens the Update available dialog (its notes, Cancel / Update now). Why: the maintainer, "shouldn't be a button,
cause auto-update is on", "still should be clickable to see what's in it"; picked look F of
`~/.pr-watch-dev/mockups/update-available-label/`.
Then (2026-11-05): the grey reason "· after the review" is gone. A running session no longer holds an update (see "prw
updates itself from a zip of the app"). "· local changes block it" and "· own commits block it" stay.
