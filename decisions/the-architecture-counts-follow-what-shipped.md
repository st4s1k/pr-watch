---
name: the-architecture-counts-follow-what-shipped
date: 2026-10-19
section: how-we-build
state: retired
---

# (Retired 2026-10-29) The architecture counts follow what shipped (2026-10-19).

Replaced by "The architecture check
is never raised". Features built since the last baseline grew `bin/watch-prs.py` (1143), `dashboard/server.py` (2925)
and the page (`dashboard_bytes` 1090451). Three new files, `bin/cardread.py` (409), `bin/checkpass.py` (402) and
`bin/threadcarry.py` (412), were over 400 lines. All are in tests/architecture.json at their size, so they can only
shrink. Three story files got rows in docs/development/architecture.md. Again on 2026-10-22: `bin/prwatch.py` (1836),
`bin/background.py` (921), `bin/setup.py` (1391), `bin/threadcarry.py` (425) and `dashboard/index.html` (3750) had
grown. Five new files were over 400 lines: `bin/devstart.py` (419), `bin/localreview.py` (413), `bin/selfreview.py`
(406), `bin/tickets/api.py` (445) and `bin/ticketstart.py` (425). Thirteen loose files got rows in docs/development/architecture.md.
Why: the tests job found `test_architecture` failing on v1.180.0; the growth had shipped without a raise. It found the
same on v1.203.2.
Then (2026-10-22) reversed: the counts are never raised to what shipped; see "The architecture check is never raised".
