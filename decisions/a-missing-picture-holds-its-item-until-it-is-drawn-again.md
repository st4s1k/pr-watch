---
name: a-missing-picture-holds-its-item-until-it-is-drawn-again
date: 2026-11-19
section: how-we-build
state: in force
---

# A missing picture holds its item until it is drawn again.

When a runner picks an item to build, it checks that every `~/.pr-watch-dev/mockups/...png` path in the item's text is
there. If a picture is missing, the item waits in `state/picture-waits.json` while the mockup agent draws it again at the
same path. The item is never parked and never built without its picture. Once you press Yes on its queue row, the wait
record goes and the item builds when it comes up again.

Why: the maintainer, 2026-11-19 16:52, "yes" to "before an item builds, the runner checks its picture is there; if it's
missing, the item waits while a new picture is drawn for your yes; redraw only when its item comes up to build".
