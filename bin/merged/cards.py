"""What the page shows of the merged PRs: those merged within merged_keep that you did not remove, others' for the
Merged list at the end of All and yours for My PRs, newest first, each with who merged it and what its branch allows:

    byYou        you merged it (the list says "you" for the login)
    branchState  "there": Delete remote branch is offered; "deleted": gone on GitHub (here or elsewhere); "fork": it
                 lives in another repo, never offered; "used": an open PR is based on it or opened from it (GitHub
                 would close that PR), not offered, usedBy names it
    usedBy       the open PRs on its branch, by number: based on it (any card), opened from it (yours: only your
                 cards know their branch; Delete asks GitHub again anyway)
    refused      what GitHub answered when it refused to delete the branch, or None

No GitHub call: the check's read (read.py), your marks (marks.py) and the open cards the page has."""
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from merged import marks, read  # noqa: E402


def open_on(open_repos):
    """{(repo name, branch): [open PRs on it, by number]} from the open cards: each one's base, and your PRs' own
    branch (a fork's left out: it is another repo's)."""
    found = {}
    for repo in open_repos:
        on = [(pr.get("base"), pr["number"]) for pr in (repo.get("prs") or []) + (repo.get("mine") or [])]
        on += [(pr.get("branch"), pr["number"]) for pr in repo.get("mine") or [] if not pr.get("fork")]
        for branch, number in on:
            if branch:
                found.setdefault((repo["name"], branch), set()).add(number)
    return {key: sorted(numbers) for key, numbers in found.items()}


def branch_state(pr, marked, used):
    """What its branch allows (module docstring): the card and Delete remote branch go by it."""
    if pr.get("fork"):
        return "fork"
    if marked.get("deleted") or not pr.get("branchThere"):
        return "deleted"
    return "used" if used else "there"


def cards(host, config, open_repos):
    """{"prs": others' merged PRs, "mine": yours, newest merged first (module docstring); "keep": merged_keep}."""
    seconds = read.keep(config)
    if not seconds:
        return {"prs": [], "mine": [], "keep": 0}
    state_dir, edge = config["state_dir"], host.clock() - timedelta(seconds=seconds)
    me = {repo["name"]: repo.get("me") for repo in config.get("repos") or []}   # the watched repos, your login in each
    still_open = {f"{repo['name']}#{pr['number']}" for repo in open_repos
                  for pr in (repo.get("prs") or []) + (repo.get("mine") or [])}
    used_on, marked_all, shown = open_on(open_repos), marks.of(state_dir), []
    for key, pr in read.read(state_dir).items():
        marked, at = marked_all.get(key) or {}, read.merged_at(pr)
        if pr.get("repo") not in me or key in still_open or marked.get("removed") or not at or at < edge:
            continue
        used = used_on.get((pr["repo"], pr.get("branch")), [])
        state = branch_state(pr, marked, used)
        shown.append(dict(pr, branchState=state, usedBy=used, refused=None if state == "deleted" else marked.get("refused"),
                          byYou=bool(pr.get("mergedBy")) and pr.get("mergedBy") == me[pr["repo"]]))
    shown.sort(key=lambda pr: pr["mergedAt"], reverse=True)
    return {"prs": [pr for pr in shown if not pr.get("mine")], "mine": [pr for pr in shown if pr.get("mine")],
            "keep": seconds}
