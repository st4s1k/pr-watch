"""Delete remote branch on a merged PR's card: its head branch deleted on GitHub, nothing else (your local branch
and the PR stay). Only a branch of the PR's own repo, still there, that no open PR is based on or opened from (GitHub
would close that PR): those are asked of GitHub first, two reads. Then one call to the refs API, a write, never tried
again once it reached GitHub (core/github.py). A refusal (no right, a protected branch) is said on the card and is one record in
the Errors panel."""
import sys
import urllib.parse

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, log  # noqa: E402
from merged import cards, marks, read  # noqa: E402

SETTLED = {"fork": (409, False, "{branch} lives in a fork: delete it there"),   # the card offers no button for these
           "deleted": (200, True, "{branch} is already deleted")}
GONE = "reference does not exist"                      # GitHub's answer for a branch already deleted (a 404 may be a
                                                       # login that may not write there: never read as deleted)


def open_on(host, repo, branch):
    """The open PRs on `branch` now, by number: based on it, or opened from it (GitHub closes both when it goes); a
    read each."""
    owner, quoted, found = repo["repo"].split("/")[0], urllib.parse.quote(branch, safe=""), set()
    for side in (f"base={quoted}", f"head={owner}:{quoted}"):
        listed = host.github.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls?state=open&{side}&per_page=10") or []
        found |= {pr["number"] for pr in listed if isinstance(pr, dict) and pr.get("number")}
    return sorted(found)


def deleted(host, state_dir, key, pr):
    """The card says "branch deleted" from now on, whoever deleted it."""
    marks.mark(state_dir, key, pr["mergedAt"], deleted=host.clock().strftime(clock.STAMP), refused=None)


def delete(host, state_dir, key, pr):
    """(status, answer) for Delete remote branch on the merged PR `pr`, its key "<repo>#<number>": {"ok",
    "message"}."""
    repo = next((entry for entry in host.config().get("repos") or [] if entry["name"] == pr.get("repo")), None)
    if not repo:
        return 404, {"ok": False, "message": f"{key}: its repo is no longer watched"}
    branch = pr.get("branch") or ""
    state = cards.branch_state(pr, marks.of(state_dir).get(key) or {}, [])
    if state in SETTLED:
        status, ok, text = SETTLED[state]
        return status, {"ok": ok, "message": text.format(branch=branch)}
    try:
        used = open_on(host, repo, branch)
    except Exception as failure:
        return 502, {"ok": False, "message": f"Not deleted: GitHub did not say which PRs are open on {branch}: "
                                             f"{log.one_line(failure, 160)}"}
    if used:
        return 409, {"ok": False, "message": f"Not deleted: #{', #'.join(map(str, used))} "
                                             f"{'is' if len(used) == 1 else 'are'} open on {branch}; GitHub would "
                                             f"close {'it' if len(used) == 1 else 'them'}"}
    try:
        host.github.gh(repo["host"], "api", "-X", "DELETE",
                       f"repos/{repo['repo']}/git/refs/heads/{urllib.parse.quote(branch, safe='/')}")
    except Exception as failure:
        text = log.one_line(failure, 200)
        if GONE in text.lower():                          # deleted elsewhere meanwhile: as done here
            deleted(host, state_dir, key, pr)
            return 200, {"ok": True, "message": f"{branch} was already deleted on GitHub"}
        marks.mark(state_dir, key, pr["mergedAt"], refused=text)
        host.report(read.SOURCE, "error", f"{key}: branch {branch} not deleted: {text}",
                    fix_hint="Your login may not delete branches there, or the branch is protected: delete it on "
                             "GitHub, or ask someone who may.", state_dir=state_dir, repo=repo["name"])
        return 502, {"ok": False, "message": f"{branch} not deleted: {text}"}
    deleted(host, state_dir, key, pr)
    host.log(state_dir, f"{key}: deleted its merged branch {branch} on GitHub (Delete remote branch)")
    return 200, {"ok": True, "message": f"Deleted {branch} on GitHub"}
