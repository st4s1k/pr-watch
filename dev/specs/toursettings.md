# The tour walks through Settings too

The maintainer (2026-10-01): "the walkthrough guide needs to do the same" (cover the settings). The tour (`TOUR` in
dashboard/index.html) stops at ⚙ only ("Everything else: repos and rules, reviews, ...").

Build:
- A part of the tour for Settings: from the ⚙ stop, Next opens Settings and walks its sections, one stop per section
  in the sidebar's order: what the section is for in one or two plain sentences and its most important field lit
  (e.g. Checking: the interval; Reviews: Approve by itself; Repos & rules: a rule). Then Search, the Save bar, and
  back to the page; closing the tour closes Settings if the tour opened it, without saving anything.
- On a phone (< 700 px) the stops follow the phone layout (the list of sections, then one section).
- Settings with unsaved changes is never opened or closed by the tour without asking (Save / Discard / Keep editing).
- Tests (test_pages, tour): every section has a stop and its target exists; the tour opens and closes Settings and
  leaves config unchanged; phone width works.
