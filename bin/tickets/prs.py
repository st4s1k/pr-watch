"""The PR of PR Watch's session on a ticket: once it is open, merged or closed, the story's next subtask may
start (subtasks.py, newest()); once merged its session ends (mergedend.py, over()). One GitHub read per check, shared
by both (Reads):
your PRs in the ticket's repo that GitHub's search finds for the key, kept when their branch names the key (the guard
lets the session push only to such a branch) and they were opened after the session's step "pr" (an hour's leeway for
the Mac's clock), the newest counted: an old PR for a reopened ticket is no answer."""
from __future__ import annotations

import sys
from datetime import datetime, timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import branches  # noqa: E402

OVER = ("merged", "closed")                            # GitHub's states of a PR no longer open, in its own words
LISTED = 20                                            # PRs read: a ticket's, never more than a few
LEEWAY = timedelta(hours=1)                            # the Mac's clock against GitHub's


def _opened_after(pr: dict, since: str) -> bool:
    """Whether the PR was opened after `since` (a clock.STAMP), less the leeway; always with no `since`."""
    if not since:
        return True
    try:
        opened = datetime.strptime(pr.get("createdAt") or "", clock.STAMP)
        began = datetime.strptime(since, clock.STAMP)
    except ValueError:
        return True                                       # a time it cannot read: the branch decides alone
    return opened >= began - LEEWAY                    # both read as UTC


def newest(host: Host, repo: dict, key: str, since: str = "", empty: dict | None = None) -> dict | None:
    """{"number", "state": "open", "merged" or "closed", "branch", and "mergedAt" and "sha" (the merge commit)
    when GitHub gives them} of the newest PR
    of yours whose branch names `key`, opened after `since` (the step "pr"'s time); None when there is none, or when
    GitHub did not answer (the next check asks again). repo: a watched repo of the config ({name, repo: "owner/name",
    host})."""
    try:
        listed = host.github.gh(repo["host"], "pr", "list", "-R", repo["repo"], "--author", "@me", "--state", "all",
                                "--search", key, "--json", "number,state,headRefName,createdAt,mergedAt,mergeCommit",
                                "--limit", str(LISTED)) or []
    except Exception:                                     # GitHub did not answer: the next check asks again
        return None
    mine = [pr for pr in listed
            if branches.naming(key, [pr.get("headRefName") or ""]) and _opened_after(pr, since)]
    if not mine:
        return empty
    found = max(mine, key=lambda pr: int(pr["number"]))
    sha = (found.get("mergeCommit") or {}).get("oid")
    return {"number": int(found["number"]), "state": (found.get("state") or "").lower(),
            "branch": found.get("headRefName") or "",
            **({"mergedAt": found["mergedAt"]} if found.get("mergedAt") else {}), **({"sha": sha} if sha else {})}


def over(found: dict | None) -> dict | None:
    """{"number", "state": "merged" or "closed", and "mergedAt" when GitHub gives it} of newest()'s PR once it is no
    longer open; None while it is open or with none."""
    if not found or found["state"] not in OVER:
        return None
    return {name: value for name, value in found.items() if name != "branch"}


class Reads:
    """One check's looks at GitHub: each ticket's PR asked once (newest()), its answer shared by the steps that ask
    after it (subtasks.py, then mergedend.py)."""

    def __init__(self, host: Host):
        self.host, self.answers = host, {}

    def newest(self, repo: dict, key: str, since: str = "", empty: dict | None = None) -> dict | None:
        """newest()'s answer, from GitHub the first time this check asks it."""
        asked = (repo["host"], repo["repo"], key, since, str(empty))
        if asked not in self.answers:
            self.answers[asked] = newest(self.host, repo, key, since, empty)
        return self.answers[asked]

    def over(self, repo: dict, key: str, since: str = "") -> dict | None:
        """over()'s answer on newest()'s."""
        return over(self.newest(repo, key, since))
