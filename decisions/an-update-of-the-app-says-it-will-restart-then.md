---
name: an-update-of-the-app-says-it-will-restart-then
date: 2026-10-12
section: product
state: in force
---

# An update of the app says it will restart, then restarts within seconds.

Right before the swap, once no running
job holds the release, the page says "Updating to vX · the app restarts by itself to finish". It never says so while
it downloads, checks the download or waits for running jobs (Update's tooltip and dialog say the wait). The app looks
at its binary every 2 s and relaunches right after the swap. The dashboard never restarts on new code while the update
still runs.
Why: the maintainer: "the app restarts after some time after update to the UI, maybe add a message or something
informing the user that it will happen, cause it's unexpected". Then, 2026-10-12, when three automatic updates covered
the page and then waited for running reviews: "why show Updating... blurred screen if you're not gonna close the app
due to work being done?".
