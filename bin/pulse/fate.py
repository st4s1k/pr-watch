"""The fate of a PR gone from the open list: merged, closed, or still open (the list missed it: one at its limit
leaves the oldest out; no move). One read per PR, GitHub's issue of it: it says whether it merged and who closed it
(who merged, for a merge)."""

FIELDS = "{state: .state, by: .closed_by.login, merged: .pull_request.merged_at}"
TIMEOUT = 30                                           # s: the check ends with this, it never waits long


def of(host, repo, number):
    """("merged" | "closed", who) for a PR of `repo` (its config entry), or (None, None) while it is open. Raises
    what gh raised."""
    found = host.github.gh(repo["host"], "api", f"repos/{repo['repo']}/issues/{number}", "--jq", FIELDS,
                           timeout=TIMEOUT) or {}
    if found.get("state") != "closed":
        return None, None
    return ("merged" if found.get("merged") else "closed"), found.get("by")
