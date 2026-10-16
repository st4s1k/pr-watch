"""The PRs of yours built on one that pr-watch rebased follow it, so none is left in conflict with its rebased commits.

When Auto-rebase or Rebase now (auto.py, now.py) pushes a PR of yours from old head O to new head N, each open PR of
yours whose base is that PR's branch and which still holds O (not N) is rebased in the same turn with
`git rebase --onto N O` (its own commits only) by steps.rebase_one: the same skips (your unpushed or uncommitted work
in its checkout, someone else's commits, conflicts, a failed check, a push meanwhile: red on its card, one warning in
Errors), the push with --force-with-lease=<branch>:<the head it read>, its private review carried over when its patches
are unchanged, and one PR comment ("Rebased on #149 `472b1ff`, which is now on main `20b8045`. This PR's diff is
unchanged."); then the PRs built on that one, base PRs first. Only pr-watch's own pushes count (kept with the base
PR's result, results.py), and a push PR Watch's own fix session made on Auto-push's word (results.fix_pushed(): its
comment "Rebased on #149's new head `472b1ff`."): a PR whose base someone else rebased is left alone, and one left
behind earlier (its private review ran then, or a version before this one) is moved at a later check, onto the base
PR's last push by pr-watch from the newest head of it the PR holds. One try per (that push, its head), as
Auto-rebase's; a PR with nothing to do is kept as "current". pushable(): a PR of yours pr-watch may push at all.
"""
from __future__ import annotations

import sys
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from rebase import outcome, results, steps  # noqa: E402


def pushable(pr):
    """A PR of yours pr-watch may push: its branch is in this repo, not a fork's."""
    return not pr.get("cross") and bool(pr.get("branch"))


def yours(host, repo):
    """Your open PRs in the repo, read from GitHub now, as the watcher's "# mine" lines give them: [{number, head,
    base, branch, cross}]."""
    listed = host.github.gh(repo["host"], "pr", "list", "-R", repo["repo"], "--author", repo["me"], "--state", "open",
                            "--limit", "100", "--json",
                            "number,author,headRefOid,headRefName,baseRefName,isCrossRepository") or []
    return [{"number": int(pr["number"]), "head": pr["headRefOid"], "base": pr["baseRefName"],
             "branch": pr["headRefName"], "cross": bool(pr.get("isCrossRepository"))}
            for pr in listed if (pr.get("author") or {}).get("login") == repo["me"]]


def base_pr(mine, pr):
    """Your PR in `mine` whose branch is this one's base, or None."""
    return next((other for other in mine if pushable(other) and other is not pr
                 and other["branch"] == pr.get("base")), None)


def built_on(mine, branch):
    """The PRs in `mine` built on `branch`, and the ones built on those, each after its base."""
    found, bases = [], [branch]
    while bases:
        under = bases.pop(0)
        for pr in mine:
            if pushable(pr) and pr.get("base") == under and pr not in found:
                found.append(pr)
                bases.append(pr["branch"])
    return found


def base_first(mine):
    """The PRs of `mine` pr-watch may push, each after the PRs it is built on."""
    def depth(pr, seen=()):
        under = base_pr(mine, pr)
        return 0 if under is None or under in seen else 1 + depth(under, seen + (pr,))
    return sorted(filter(pushable, mine), key=depth)


def push_under(mine, pr, kept):
    """pr-watch's last push of the PR this one is built on: {"number", "pushes" (its pushes, oldest first), "head"
    (the head it pushed over), "newHead", "base" (what it was on), "on" (the sha of that base it was put on, while
    its last result is that push, else None), "current" (its head as `mine` read it), "kind" ("fixed" for a push of
    PR Watch's own fix session, else "moved")}, or None. From the records
    alone (kept: results.results()), no git."""
    under = base_pr(mine, pr)
    last = kept.get(int(under["number"])) if under else None
    pushes = results.pushes(last)
    if not pushes or not under or not last:
        return None
    old, new, base, *by = pushes[-1]
    fixed = by == [results.FIX]
    return {"number": int(under["number"]), "pushes": pushes, "head": old, "newHead": new, "base": base,
            "on": last.get("main") if last.get("newHead") == new and not fixed else None, "current": under["head"],
            "kind": "fixed" if fixed else "moved"}


def tried(last, push, head):
    """True when this PR was moved onto that push's head already, or tried or found current on it at this head."""
    return last.get("main") == push["newHead"] and (last.get("state") == "rebased" or last.get("head") == head)


def waits_on(mine: List[Dict[str, Any]], pr: Dict[str, Any],
             kept: Dict[int, Dict[str, Any]]) -> Optional[Dict[str, Any]]:
    """pr-watch's push of the PR this one is built on, when this one may be left behind by it (not moved onto it or
    tried on it at this head), else None. From the records alone (kept: results.results()): git says for sure
    (left_behind())."""
    push = push_under(mine, pr, kept) if pushable(pr) else None
    return push if push and not tried(kept.get(int(pr["number"])) or {}, push, pr["head"]) else None


def waiting(host, config, repo, mine):
    """True when a PR in `mine` may be left behind by pr-watch's push of its base PR: the turn must look (it
    fetches)."""
    kept = results.results(host, config, repo["name"])
    return any(waits_on(mine, pr, kept) for pr in mine)


def holds(where, commit, head):
    return git.run(where, "merge-base", "--is-ancestor", commit, head)[0] == 0


def replaced(push):
    """The heads of the base PR that pr-watch's pushes left behind, newest first (not its last push's own)."""
    heads = []
    for old, new, *_ in reversed(push["pushes"]):
        heads += [sha for sha in (new, old) if sha != push["newHead"] and sha not in heads]
    return heads


def left_behind(host, config, repo, where, pr, push, last):
    """The head of the base PR this PR still holds, from which it moves onto the push's new head; None when it needs
    nothing (kept as "current"), or when the base PR's branch is no longer pr-watch's push (someone else pushed it
    since) or a head is not fetched yet."""
    head, new = pr["head"], push["newHead"]
    if tried(last, push, head):
        return None
    if any(git.run(where, "cat-file", "-e", f"{sha}^{{commit}}")[0] for sha in (head, push["current"], new)):
        return None                                   # not fetched yet: the next check
    ours = push["current"] in (push["head"], new) or holds(where, new, push["current"])
    upstream = None if holds(where, new, head) else \
        next((sha for sha in replaced(push) if holds(where, sha, head)), None)
    if ours and upstream:
        return upstream
    outcome.note_current(host, config, repo["name"], int(pr["number"]), new, head)
    return None


def next_behind(host, config, repo, where, mine, kept, skip, roots):
    """(pr, the push under it, the head it moves from) of the first PR left behind, base PRs first, not in `skip`; or
    None."""
    for pr in base_first(mine):
        number = int(pr["number"])
        push = push_under(mine, pr, kept)
        if not push or number in skip or (roots is not None and push["number"] not in roots):
            continue
        upstream = left_behind(host, config, repo, where, pr, push, kept.get(number) or {})
        if upstream:
            return pr, push, upstream
    return None


def follow(host, config, repo, where, mine, review, busy=(), stop=lambda: False, roots=None):
    """Moves each PR in `mine` that pr-watch's push of its base PR left behind, base PRs first (one moved here is the
    base of the next). busy: the PR numbers a private review runs on now (passed over: a later check, or Rebase now
    again); roots: only the PRs built on these numbers (a Rebase now's), else any; review: its private review after
    the push (steps.rebase_one). Returns [(number, result, its actions.log line or None)] of the ones it tried or
    passed over."""
    done, roots = [], None if roots is None else set(roots)
    while not stop():
        found = next_behind(host, config, repo, where, mine, results.results(host, config, repo["name"]),
                            {number for number, _, _ in done}, roots)
        if not found:
            break
        pr, push, upstream = found
        number = int(pr["number"])
        if number in busy:
            done.append((number, {"state": "left", "text": "not rebased: its private review runs now; Rebase now on "
                                                           "its card moves it once that is done"}, None))
            continue
        done.append(move(host, config, repo, where, pr, push, upstream, review))
        if roots is not None and done[-1][1]["state"] == "rebased":
            roots.add(number)
    return done


def move(host, config, repo, where, pr, push, upstream, review):
    """Rebases one PR left behind by `push` from `upstream` onto the push's new head, pushes it and keeps its result:
    (number, result, its actions.log line)."""
    number = int(pr["number"])
    parent = {"kind": push["kind"], "number": push["number"], "base": push["base"], "on": push["on"]}
    result = steps.rebase_one(host, config, repo, where, dict(pr, number=number), pr["base"], push["newHead"], review,
                              upstream=upstream, parent=parent)
    return number, result, outcome.record(host, config, repo, number, pr["head"], result)
