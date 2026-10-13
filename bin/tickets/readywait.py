"""What holds Ready (autoready.py) on a draft PR by its own facts, in the row's words (own.py): its base, its checks and
the tests nobody ran. A stacked PR waits until its base is the repo's default branch. Its checks, as the check read
them on its head and as Merge reads them (bin/cardread.py ci_of's state): at least one ran, all are done, none
failed; a repo's CI that runs only on PRs into main never ran on a stacked one. Then the plan's "Not run by CI:" holds
it: tests that ran neither here nor in CI wait for someone to run them. "Tests not run here:" alone no longer holds
it: CI ran them. The PR is bin/ticketfacts.py's {repo, number, draft, base, main (the repo's default branch),
checks (the state)}."""
from __future__ import annotations

PASSED = "green"                                       # ci_of's state: at least one ran, all done, none failed
CHECKS = {   # the other states of its checks: what Ready waits for
    "none": "waits for CI to run",
    "running": "waits for its checks",
    "red": "waits: a check failed",
    "amber": "waits: a check failed",
}
UNREAD = CHECKS["none"]                                # no checks read of it yet


def checks(pr: dict) -> str:
    return CHECKS.get(pr.get("checks") or "", UNREAD)


RULES = (   # (holds(said, pr), words(said, pr)), in order: the first that holds is what the row says
    (lambda said, pr: not pr.get("main") or pr.get("base") != pr["main"],
     lambda said, pr: f"waits until its base is {pr.get('main') or 'the default branch'}"),
    (lambda said, pr: pr.get("checks") != PASSED, lambda said, pr: checks(pr)),
    (lambda said, pr: bool((said.get("plan") or {}).get("notByCi")), lambda said, pr: "waits: tests not run by CI"),
)


def words(said: dict, pr: dict) -> str:
    """What the PR waits for before Ready, "" for nothing here. said: work.record() (its plan); pr: as above."""
    return next((say(said, pr) for holds, say in RULES if holds(said, pr)), "")
