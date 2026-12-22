---
name: error-records-can-be-listed-and-acknowledged-from
date: 2026-10-06
section: how-we-build
state: in force
---

# Error records can be listed and acknowledged from a terminal: `errors` and `errors-ack`.

`errors [--all] [--json]` lists the open
ones (`--all`: every one), newest first; `errors-ack <id>… | --all` acknowledges them as the Errors panel's
Acknowledge does and prints how many. Both go through the errors feature's read_errors / acknowledge (their
lock), in `bin/errors/ctl.py` (its command line `bin/errorsctl.py`). `--json` keeps a stable shape. A field is
added, never renamed or removed. They are PR Watch's own commands, for a terminal and scripts; nothing in PR Watch
names who calls them. `prwatch.py errors` stays until the maintainer says otherwise.
Why: on 2026-10-06, the maintainer confirmed placing error ack in `pr-watch-ctl.sh` and stressed that PR Watch should not depend on other tools.

Then (2026-12-22): `pr-watch-ctl.sh` is gone. Both words live in `crates/ticket-workflow/src/errorwords.rs`.
Was: Error records can be listed and acknowledged from pr-watch-ctl.sh.
