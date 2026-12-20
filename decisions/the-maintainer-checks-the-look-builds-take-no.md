---
name: the-maintainer-checks-the-look-builds-take-no
date: 2026-10-23
section: how-we-build
state: in force
---

# The maintainer checks the look; builds take no screenshots (2026-10-23).

A look build copies its mockup's
values and shoots nothing: no side-by-side picture, no shot in an item's Test line; ship-docs asks for none. A UI
change is still shown as a mockup before it is queued, every time. The docs pictures stay. Why: the maintainer chose to act as the visual reviewer and cut slow headless Chrome tests for speed and lower usage. They also insisted on previewing every UI change in a mockup before queuing it.
Then (2026-10-26): a feature's look is now covered by its own tests too (each "What you'll see" line has a test). The
line "a look's Test line says none" no longer holds for features ("Shipping never waits for tests", its Then of
2026-10-26).
