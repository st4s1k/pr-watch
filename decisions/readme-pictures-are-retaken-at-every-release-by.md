---
name: readme-pictures-are-retaken-at-every-release-by
date: 2026-09-28
section: how-we-build
state: in force
---

# README pictures are retaken at every release, by `bin/release.sh`

(`docs/development/make-theme-preview.sh`
and `docs/development/make-screenshots.sh`, from the test fixtures, with the version being released in the header).
The ones that changed go into the release commit, each in the folder of the doc that shows it. Not per
commit. The nine with the header are the whole dashboard, a repo's tab, the header and its check menu, the tour and
the phone. The other three are the update dialog, What's new and the themes. These nine change every release (about 2
MB). The Settings sections, Errors and Activity hide the page behind their sheet, and the other parts are taken alone.
So they change only with their part.
Why: the maintainer: "every release should have updates, no need to do it every commit". The pictures taken by hand
fell behind the UI (old controls row, "Settings" as a word, a commit hash in the header).

Then (2026-12-07) docs pictures show no version in their header. A release commits only the pictures whose look changed. Was: the header showed the version being released, so nine pictures changed at every release. Why: releases come 4 to 6 times a day, and the maintainer picked no version on 2026-12-07, in [docs-sweep-pictures-1].
