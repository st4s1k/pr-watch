---
name: every-failure-goes-through-one-error-model-prwatch
date: 2026-09-26
section: how-we-build
state: in force
---

# Every failure goes through one error model: `prwatch.report()`.

One record per distinct error in
`<state_dir>/errors.log` (count, first and last seen, severity, fix hint, link), shown in the dashboard's Errors
panel. The chip, the banners and actions.log keep working beside it. A new failure path reports there too.
Why: failures were handled in several places, and some left no trace the user could find.
