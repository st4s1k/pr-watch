"""What a PR of yours waits for before Merge merges it, in its card's words. Pure: the facts come in, the words go out.

A PR's facts, as its card has them: base, draft, reviewDecision (GitHub's), ci {"state"} (cardread.ci_of: the
repo's Stale main check left out), staleMain {"state"} or None, mergeable (GitHub's), and what is open on its card:
findings (its private review's, of its head), local (fixes in your checkout, not pushed), stale (a review of an
earlier head left some open), calls (what waits for your call), comments (teammates' open threads), reviewing (its
private review runs or waits in line), rebased (Auto-rebase pushed it at this check: its checks run again), behind
(how many of main's commits its head lacks, by the check's compare; None: not known). In a repo without a Stale main
check, behind is what keeps a head that is not current with main from merging: a PR that removes a method can break
main with no conflict, when a PR merged before it still calls that method."""

READY = "merges when approved and green"


def plural(count, word):
    return f"{count} {word}{'' if count == 1 else 's'}"


# In order, the first that holds is what the card says: (holds(pr), its words(pr)). A new wait is a new row.
WAITS = (
    (lambda pr: pr.get("draft"), lambda pr: "waits: it is a draft"),
    (lambda pr: pr.get("reviewing"), lambda pr: "waits for its private review"),
    (lambda pr: pr.get("findings"), lambda pr: f"waits for {plural(pr['findings'], 'open finding')}"),
    (lambda pr: pr.get("local"), lambda pr: "waits for your push of the fixes"),
    (lambda pr: pr.get("stale"), lambda pr: "waits for a review of its last push"),
    (lambda pr: pr.get("calls"), lambda pr: "waits for your call"),
    (lambda pr: pr.get("comments"), lambda pr: f"waits for {plural(pr['comments'], 'open comment')}"),
    (lambda pr: pr.get("reviewDecision") == "CHANGES_REQUESTED", lambda pr: "waits: changes requested"),
    (lambda pr: pr.get("reviewDecision") != "APPROVED", lambda pr: "waits for an approval"),
    (lambda pr: pr.get("mergeable") == "CONFLICTING", lambda pr: "waits: it conflicts with main"),
    (lambda pr: ((pr.get("staleMain") or {}).get("state")) == "red", lambda pr: "waits: Stale main, update the branch"),
    (lambda pr: not pr.get("staleMain") and not pr.get("rebased") and (pr.get("behind") or 0) > 0,
     lambda pr: "waits: behind main"),                 # rebased at this check: the card still has the old head
    (lambda pr: ((pr.get("ci") or {}).get("state")) in ("red", "amber"), lambda pr: "waits: a check failed"),
    (lambda pr: pr.get("rebased") or ((pr.get("ci") or {}).get("state")) != "green"
     or ((pr.get("staleMain") or {}).get("state")) == "pending", lambda pr: "waits for checks"),
    (lambda pr: not pr.get("staleMain") and pr.get("behind") is None, lambda pr: "waits for a compare with main"),
    (lambda pr: pr.get("mergeable") != "MERGEABLE", lambda pr: "waits for GitHub to check it merges"),
)


def waits(pr, main):
    """(kind, words): "base" for a PR into another branch than `main` (never merged), "waits" with the first thing it
    waits for, or "ready". No `main` (the repo's default branch not read yet): it waits."""
    if not main:
        return "waits", "waits for the next check"
    if pr.get("base") != main:
        return "base", f"not merged: its base is {pr.get('base')}"
    for holds, words in WAITS:
        if holds(pr):
            return "waits", words(pr)
    return "ready", READY
