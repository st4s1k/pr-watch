"""What a PR of yours waits for before Merge merges it, in its card's words. The facts come in, the words go out (a
time in them as the pages say it: core/clock.py).

A PR's facts, as its card has them: base, draft, reviewDecision (GitHub's), ci {"state", "runningChecks"}
(cardread.ci_of: the repo's Stale main check left out), staleMain {"state"} or None, mergeable (GitHub's), and what is
open on its card: findings (its private review's, of its head), local (fixes in your checkout, not pushed), stale (a
review of an earlier head left some open), calls (what waits for your call), comments (teammates' open threads),
readers (the teammates yet to read your "not changed" reply: bin/teamcomments/readback.py),
reviewing (its private review runs or waits in line), rebased (Auto-rebase pushed it at this check: its checks run
again), waitsFor (who its story waits for outside GitHub: bin/waitmark.py; "you": a mark on you; None: nobody), after (another PR of its
ticket it merges after, {"pr": "web #45", "closed"}: bin/waits/after.py; None: none), behind (how many of
main's commits its head lacks, by the check's compare; None: not known), mergeState (GitHub's mergeStateStatus) and
missingChecks (while GitHub blocks it, the checks an open PR into its base ran that it never ran: bin/myprs/),
approvedAt (the commits a person approved, PR Watch's own approvals left out: approval.people()) and sameAs (the
earlier heads among them the head only rebased: approval.compare()). In a
repo without a Stale main check, behind is what keeps a head that is not current with main from merging: a PR that
removes a method can break main with no conflict, when a PR merged before it still calls that method."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from automerge import approval  # noqa: E402

READY = "merges when approved and green"


def plural(count, word):
    return f"{count} {word}{'' if count == 1 else 's'}"


def running(pr):
    """The checks GitHub requires that still run on the PR's head, the oldest first: Merge waits for these by name.
    One it does not require holds the merge as "waits for checks" without a name."""
    return [check for check in (pr.get("ci") or {}).get("runningChecks") or [] if check.get("required")]


def running_words(pr):
    """"waits for test (running since 17:24)": their names, and when the oldest started, as the pages say a time."""
    checks = running(pr)
    since = checks[0].get("since")
    names = ", ".join(check["name"] for check in checks)
    return f"waits for {names}" + (f" (running since {clock.when(since)})" if since else "")


# Required checks that run, named. Rebased at this check: they ran on the old head. Stale main pending: it waits for
# that too, without a name.
RUNNING = (lambda pr: running(pr) and not pr.get("rebased") and ((pr.get("staleMain") or {}).get("state")) != "pending",
           running_words)
COMPARE = (lambda pr: not pr.get("staleMain") and pr.get("behind") is None, lambda pr: "waits for a compare with main")
MERGEABLE = (lambda pr: pr.get("mergeable") != "MERGEABLE", lambda pr: "waits for GitHub to check it merges")


def blocked_words(pr):
    """Why GitHub blocks a PR its card holds for nothing: the checks it never ran that an open PR into its base ran,
    else a rule PR Watch cannot read (a required check no open PR ran, conversation resolution, a ruleset)."""
    missing = pr.get("missingChecks") or []
    return (f"GitHub blocks the merge: {', '.join(missing)} never ran on this PR" if missing
            else "GitHub blocks the merge: a rule of the repo PR Watch cannot read")


# GitHub blocks it while nothing on its card holds it: last, so a reason of the card's own is said first. The
# maintainer, 2026-10-13, on a PR moved to main from a feature branch, all green on its card: "now what's holding the
# merge?".
BLOCKED = (lambda pr: pr.get("mergeState") == "BLOCKED", blocked_words)


def only_checks(pr):
    """"checks" when the required checks that run are all Merge waits for: every check that runs is required, none
    that GitHub requires failed (one it does not require never holds the merge), and nothing after them holds, so
    the card can say "then Merge merges it"; else "waits"."""
    ci = pr.get("ci") or {}
    alone = (all(check.get("required") for check in ci.get("runningChecks") or [])
             and not any(check.get("required") for check in ci.get("failing") or []))
    return "checks" if alone and not any(holds(pr) for holds, _ in (COMPARE, MERGEABLE)) else "waits"


# Its story waits for someone outside GitHub (a wait mark): held until the mark is cleared, before anything else. A
# mark on you ("you": waits.waits_for()) is your go: never your own name.
HELD = (lambda pr: pr.get("waitsFor"),
        lambda pr: "held: your go" if pr["waitsFor"] == "you" else f"held: waits for {pr['waitsFor']}")
# It merges after another PR of its ticket (the plan's Merges first): held till that one merges; closed unmerged, till
# your Clear.
AFTER = (lambda pr: pr.get("after"),
         lambda pr: f"held: {pr['after']['pr']} closed unmerged" if pr["after"].get("closed")
         else f"held: waits for {pr['after']['pr']} to merge")
# In order, the first that holds is what the card says: (holds(pr), its words(pr)). A new wait is a new row.
REVIEW = (   # what My PRs' private review leaves open on it (My tickets' Ready waits for these too)
    (lambda pr: pr.get("reviewing"), lambda pr: "waits for its private review"),
    (lambda pr: pr.get("findings"), lambda pr: f"waits for {plural(pr['findings'], 'open finding')}"),
    (lambda pr: pr.get("local"), lambda pr: "waits for your push of the fixes"),
    (lambda pr: pr.get("stale"), lambda pr: "waits for a review of its last push"),
    (lambda pr: pr.get("calls"), lambda pr: "waits for your call"),
)
WAITS = (
    HELD,
    AFTER,
    (lambda pr: pr.get("draft"), lambda pr: "waits: it is a draft"),
    *REVIEW,
    (lambda pr: pr.get("comments"), lambda pr: f"waits for {plural(pr['comments'], 'open comment')}"),
    (lambda pr: pr.get("readers"), lambda pr: f"waits for {', '.join(pr['readers'])} to read your reply"),
    (lambda pr: pr.get("reviewDecision") == "CHANGES_REQUESTED", lambda pr: "waits: changes requested"),
    (lambda pr: pr.get("reviewDecision") != "APPROVED" or not pr.get("approvedAt"), lambda pr: "waits for an approval"),
    # GitHub kept an approval over a push of new code: a person must see the new commit (only a rebase since: it counts)
    (lambda pr: not approval.covered(pr), lambda pr: "waits for an approval of the new commit"),
    (lambda pr: pr.get("mergeable") == "CONFLICTING", lambda pr: "waits: it conflicts with main"),
    (lambda pr: ((pr.get("staleMain") or {}).get("state")) == "red", lambda pr: "waits: Stale main, update the branch"),
    (lambda pr: not pr.get("staleMain") and not pr.get("rebased") and (pr.get("behind") or 0) > 0,
     lambda pr: "waits: behind main"),                 # rebased at this check: the card still has the old head
    (lambda pr: ((pr.get("ci") or {}).get("state")) == "red", lambda pr: "waits: a check failed"),   # "amber": only checks not required fail
    RUNNING,
    (lambda pr: pr.get("rebased") or ((pr.get("ci") or {}).get("state")) not in ("green", "amber")
     or ((pr.get("staleMain") or {}).get("state")) == "pending", lambda pr: "waits for checks"),
    COMPARE,
    MERGEABLE,
    BLOCKED,
)
KINDS = {RUNNING: only_checks, HELD: lambda pr: "held", AFTER: lambda pr: "held",
         BLOCKED: lambda pr: "blocked"}   # a row's kind when not "waits"


def waits(pr, main):
    """(kind, words): "base" for a PR into another branch than `main` (never merged), "waits" with the first thing it
    waits for ("checks" when that is only the required checks that run: only_checks(); "held" while its story waits
    for someone; "blocked" when only GitHub holds it), or "ready". No `main` (the repo's default branch not read yet): it waits."""
    if not main:
        return "waits", "waits for the next check"
    if pr.get("base") != main:
        return "base", f"not merged: its base is {pr.get('base')}"
    for row in WAITS:
        holds, words = row
        if holds(pr):
            return KINDS.get(row, lambda pr: "waits")(pr), words(pr)
    return "ready", READY
