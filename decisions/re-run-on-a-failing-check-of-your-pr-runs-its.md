---
name: re-run-on-a-failing-check-of-your-pr-runs-its
date: 2026-10-13
section: product
state: in force
---

# Re-run on a failing check of your PR runs its failed jobs again, on GitHub.

A My PRs card's failing check
that is a GitHub Actions run (its Details link names the run) ends with Re-run. It runs `gh run rerun <run> --failed`
for that run, of the PR's head as the last check read it (`dashboard/checkrerun.py`). It is kept with PR Watch's own
re-runs in the PR's failing-checks record, "by": "you". The row says "re-running · started 01:20" until the check
reports; a second press meanwhile does nothing; once it fails again, Re-run is back. A check of another CI has none.
It works from the phone, and it tells no session. The page grows by about 1.4 KB (the button, its words, a gallery
state): `dashboard_bytes` raised by that.
Why: the accepted card picture showed Re-run on a failing check, which did not exist. The maintainer, 2026-10-13:
"I think your picks are reasonable" (the pick: queue Re-run).
Then (2026-12-17): Re-run works on optional failing checks and draft PRs too, not only required checks on ready PRs.
