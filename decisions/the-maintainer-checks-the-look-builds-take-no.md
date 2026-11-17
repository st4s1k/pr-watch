---
name: the-maintainer-checks-the-look-builds-take-no
date: 2026-10-23
section: how-we-build
state: in force
---

# The maintainer checks the look; builds take no screenshots (2026-10-23).

A look build copies its mockup's
values and shoots nothing: no side-by-side picture, no shot in an item's Test line; ship-docs asks for none. A UI
change is still shown as a mockup before it is queued, every time. The docs pictures stay. Why: the maintainer, "I'm
your headless chrome remember? we decided to reduce tests in favor of speed and economy, especially headless chrome
tests", "yes"; "when I ask for UI changes I ALWAYS want to preview the changes before queueing them".
Then (2026-10-26): a feature's look is now covered by its own tests too (each "What you'll see" line has a test). The
line "a look's Test line says none" no longer holds for features ("Shipping never waits for tests", its Then of
2026-10-26).
