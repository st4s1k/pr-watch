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
Why: with auto-update on, the maintainer wanted Check for updates to install right away instead of showing an Update button. When an update would stop running jobs, it explains why instead.
Then (2026-10-24) while an update installs, the Update button is hidden, whatever started it; the version's tooltip
says it installs. With auto-update on it shows only when the update waits on a running job or local changes or a
diverged copy block it. Why: seeing an Update button during auto-update whose click said one was already running, the maintainer hid it unless useful.
Then (2026-10-27) with auto-update on, a waiting update is no button. It is a small download icon, "v<new> available",
then the reason in grey ("· after the review", "· local changes block it", "· own commits block it"). Clicking the
text opens the Update available dialog (its notes, Cancel / Update now). Why: the maintainer wanted a clickable status label instead of a button when auto-update is on, and picked look F of `~/.pr-watch-dev/mockups/update-available-label/`.
Then (2026-11-05): the grey reason "· after the review" is gone. A running session no longer holds an update (see "prw
updates itself from a zip of the app"). "· local changes block it" and "· own commits block it" stay.
