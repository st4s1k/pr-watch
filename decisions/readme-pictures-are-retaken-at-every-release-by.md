---
name: readme-pictures-are-retaken-at-every-release-by
date: 2026-09-28
section: how-we-build
state: in force
---

# Docs pictures are redrawn at every release from the window test scenes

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

Then (2026-12-08) the release cut redraws the docs pictures from the window test scenes in `crates/window/tests/docs.rs`, through `prw-dev run docs-pictures`. It commits only those whose pixels changed. Was: `bin/release.sh` drew them with `make-screenshots.sh`, which ee1e77342 removed on 2026-11-06. Why: from that day no release redrew a picture, and the README showed the old web page.

Then (2026-12-15) `docs/screenshots.json` maps every picture under `docs/` to its last-updated release version, its scene kind (`app`, `dev`, or `hand`), and its hash; `docs/development/devboard.png` moves from hand-drawn to a `--features dev` scene (`docs::dev_pictures`). `prw-dev run docs-pictures` redraws outdated screenshots once per full release (`vX.Y.0`, skipping patch cuts `vX.Y.Z` unless stale/missing or `--force`) and updates `docs/screenshots.json` in the release commit. Why: the maintainer, 2026-12-15: "add a tracking system, maybe a file or something, to map screenshots to versions, and update outdated screenshots once per full release".
