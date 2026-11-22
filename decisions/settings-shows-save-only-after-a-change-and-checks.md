---
name: settings-shows-save-only-after-a-change-and-checks
date: 2026-11-08
section: product
state: in force
---

# Settings checks each field with the rules Save applies: the page shows Save only after a change, the window saves each field at once.

A value
that breaks its rule is red with the rule under it, also one already wrong when Settings opens. A Save with a problem
saves nothing, puts the cursor in the first field to fix and names them at the top. The rules live once, in
`bin/setup.py` (`RULES`) and, for the rows of its lists, `bin/settings/rows.py` (`ROW_RULES`). The page gets them with
the config and never keeps its own. Why: the maintainer set the update check to 30 s and missed the small red "at
least 300" line far down the sheet. A Save that is always there invites saving nothing. Two sets of rules would drift
apart. Then (2026-11-08) the page checks at the keystroke with the server's rules (`fields::page()`, sent in the
page). The server's check follows with no pause and still owns the rows, the grid, the dot and the bar. The rules now
live in `crates/features/settings/src/fields.rs` (`FIELDS`), not `bin/setup.py` (`RULES`). Why: the maintainer,
2026-11-08, "red text at once, checked in the page, no 300 ms pause". Then (2026-11-11 16:49): a dropped connection to
GitHub never refuses a save. The save goes through and each repo row says in grey "not checked, GitHub does not
answer". A real no from GitHub still refuses, for example a wrong login or a repo gh cannot read. The band never says
"gh is not logged in" for a dropped connection. Why: the maintainer could not save one change with no internet, "why
should lack of internet prevent me to save the settings", then "ok" to [settings-save-offline-1]. Then (2026-11-22):
in the new window a field saves on Enter or when you leave it, with the same `FIELDS` rules. A refusal keeps your
typing with the rule under it, and Undo last save stays the way back. Why: the item, confirmed 2026-11-20.
