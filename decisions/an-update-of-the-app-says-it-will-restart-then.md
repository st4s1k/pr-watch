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
Why: the maintainer asked for a message warning that the app will restart after updating. Then on 2026-10-12, three automatic updates covered the page while waiting for running reviews. They asked not to blur the screen while work still runs.
