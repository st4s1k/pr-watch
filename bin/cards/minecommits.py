"""A PR of yours keeps one commit: its My PRs card says "2 commits: fold them into one" when it has more
(ui/onecommit/). The count is GitHub's, the commits' totalCount in the query that reads the PR's checks
(cardread.checks_of): read again only when its head moved (a new commit always moves it), or when the last check's card
does not know it at that head. Else the card keeps the last check's count. Nothing goes to GitHub.
"""


def count(node):
    """A PR's commits as its part of cardread's CHECKS query answers them; None when it does not say."""
    total = ((node or {}).get("commits") or {}).get("totalCount")
    return total if isinstance(total, int) and not isinstance(total, bool) else None


def kept(before):
    """{number: (head, commits)} of the last check's cards of yours (before: their "mine") that knew their count; one
    that did not (a card from before the count was read, or an answer without it) is asked again."""
    return {pr["number"]: (pr.get("head"), pr["commits"]) for pr in before or []
            if isinstance(pr.get("number"), int) and count({"commits": {"totalCount": pr.get("commits")}}) is not None}


def wanted(mine, last):
    """The numbers of your PRs whose count is not known at their head (last: kept())."""
    return [pr["number"] for pr in mine if (last.get(pr["number"]) or (None,))[0] != pr["head"]]


def of(pr, read, last):
    """A PR of yours's "commits": as read now (read: {number: its part of the answer}), else as the last check read it
    at the same head; None while not known."""
    found = count(read.get(pr["number"]))
    if found is not None:
        return found
    head, commits = last.get(pr["number"]) or (None, None)
    return commits if head == pr["head"] else None
