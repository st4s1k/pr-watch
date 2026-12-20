---
name: settings-and-the-dialogs-are-look-as-surface-flat
date: 2026-10-08
section: how-we-build
state: in force
---

# Settings and the dialogs are look A's surface: flat, a section's corners, titles in Ubuntu Sans.

Settings, the
other sheets (presets, Errors, the terminal) and every dialog have one flat surface with no shadow. It has 14 px
corners (`--r-surface`) and an inner edge of 18 px (`--pad`). Their titles and a Settings section's heading are in the
title font and colour. A section's heading is 15.5 px at 650, as on the page. Settings' rows and a dialog's
foot are split by the faint line (`--hair`). The sidebar, the fields and the buttons keep their places
and words.
Why: the spec of "One look across the app" (`specs/applook-rows.md`, point 10): "Settings, dialogs and the other
panels take the same surfaces, headings, switches and spacing". On 2026-10-08, the maintainer noted 3D styling looks too old-school.
