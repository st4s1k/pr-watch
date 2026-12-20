---
name: grey-cards-always-say-why-in-a-line-over-both
date: 2026-10-06
section: product
state: in force
---

# Grey cards always say why, in a line over both columns

(PRs, Repos, Recent), blurred under it. They go grey only
when something is wrong, never for a check that runs. Wrong means the check could read no repo (with Retry, which is
Check now). It also means a server that restarts or stopped, an update installing. The header, the controls and the
tabs row stay usable; the line goes the moment fresh data comes. A check that runs is said by the chip alone; a page
shown again keeps its cards sharp (the panel and the phone alike). Why: the maintainer noted the app greyed out with no explanation. They asked for a clear overlay spinner blurring all elements instead of only the PR column. Never blur for a read that runs. Repeated UI blurring annoyed the maintainer when checks and sync could share one call (2026-10-06, covering cards for ~15 s per return).
