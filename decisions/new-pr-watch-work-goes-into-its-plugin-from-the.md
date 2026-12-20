---
name: new-pr-watch-work-goes-into-its-plugin-from-the
date: 2026-10-22
section: how-we-build
state: in force
---

# New PR Watch work goes into its plugin from the start; a build that touches a loose file moves it.

A feature is
built in `bin/<feature>/` (its `api.py`, `README.md`, `tests/`) the day it is written. It is never a new loose file in
`bin/` or a new block in `bin/watch-prs.py`, `bin/prwatch.py` or `dashboard/server.py` to be moved out later. A build
that changes a loose file under 200 lines moves it into its plugin in the same build (docs/development/architecture.md names the
plugin). A bigger one gets its move-out queued next. Queued items name the plugin, never a loose file to extend.
Why: "New features ship as plugins" sat inside the move-outs entry. So items kept adding loose files (197 in `bin/`
against 30 plugins on 2026-10-22; 13 new ones that day). On 2026-10-22, the maintainer applied the plugin rule to PR Watch and approved both proposals.
