"""The conflict check: a conflict with main gets a short pass that suggests the resolution, and finding it is code.
At the watcher's check each open PR based on the default branch is trial-merged into main here (no Claude); only a PR
in conflict gets a short session, the conflict pass, which the top runs (bin/conflictpass.py: `pass_`).

look(), after the check's reads: in pr-watch's own clone (clone.py: <state_dir>/checkouts/<repo>, never your folder),
for each open PR whose (main head, PR head) pair it has not looked at yet, `git merge-tree --write-tree --name-only
--no-messages <main> <head>`: nothing is checked out, no worktree is touched. main's head comes from `git ls-remote`
first; the clone is fetched only when main or a head moved.
  - no conflict: nothing; a suggestion comment it posted earlier is deleted (the conflict is gone), a private one on
    your card dropped, a conflict pass in line taken off (pass_.drop());
  - a conflict: one event line ("conflicts with main after #12 merged: a.py, b.py", the merges since the PR's base
    that touched those files, when known) and, once per (PR head, set of conflicting files), the top's decision as an
    event (pass_.decide(): the pass put in line, or nothing for a PR that is Not reviewed). The size limit reads the
    PR's diff in the conflicting files only. pass_.wanted() false for every PR and nothing said before: no clone, no
    fetch.
The pass's steps: conflictsteps.py. The record: conflictrecord.py."""
from __future__ import annotations

import json
import os
import re
import sys
from typing import Any, Callable, Dict, List, Optional, Protocol

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from core.clock import STAMP  # noqa: E402
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from rebase import clone, conflictrecord  # noqa: E402


class Pass(Protocol):
    """The conflict pass, as the top runs it (bin/conflictpass.py): whether a PR may get one at all (its setting on,
    and not a Not reviewed PR of someone else), its decision as an event in the event line's words (the pass put in
    line when it is due; None: Not reviewed, nothing at all), and one in line taken off."""

    def wanted(self, pr: Dict[str, Any]) -> bool: ...

    def decide(self, pr: Dict[str, Any], conflict: Dict[str, Any]) -> Optional[str]: ...

    def drop(self, pr: Dict[str, Any]) -> None: ...


def trial(where, main, head):
    """The files a merge of `head` into `main` leaves in conflict ([] for a clean one), or None when git cannot tell
    (a commit missing, an error)."""
    code, out, _ = git.run(where, "merge-tree", "--write-tree", "--name-only", "--no-messages", main, head,
                           timeout=120)
    if code not in (0, 1):
        return None
    lines = out.splitlines()
    return [] if code == 0 else [line for line in lines[1:] if line.strip()]


def merges_after(where, base, main, files):
    """The PRs merged into main since the PR's base that touched those files ("#12"), from their subjects."""
    code, out, _ = git.run(where, "log", "--reverse", "--format=%s", f"{base}..{main}", "--", *files, timeout=60)
    found = []
    for subject in out.splitlines() if code == 0 else []:
        hit = re.search(r"\(#(\d+)\)\s*$", subject) or re.search(r"Merge pull request #(\d+)", subject)
        if hit and f"#{hit.group(1)}" not in found:
            found.append(f"#{hit.group(1)}")
    return found


def size_in(where, base, head, files):
    """The PR's own diff in the conflicting files: lines added and deleted."""
    code, out, _ = git.run(where, "diff", "--numstat", f"{base}..{head}", "--", *files, timeout=60)
    total = 0
    for line in out.splitlines() if code == 0 else []:
        parts = line.split("\t")
        total += sum(int(part) for part in parts[:2] if part.isdigit())
    return total


def default_branch(host, repo, data):
    if not data.get("_default"):
        data["_default"] = clone.default_branch(host, repo)
    return data["_default"]


def have(where, head, number):
    """True when the clone has the PR's head (a fork's is fetched from its pull ref)."""
    if git.run(where, "cat-file", "-e", f"{head}^{{commit}}")[0] == 0:
        return True
    return git.fetch_head(where, number) and git.run(where, "cat-file", "-e", f"{head}^{{commit}}")[0] == 0


def event_text(files, after):
    return ("conflicts with main" + (f" after {', '.join(after)} merged" if after else "")
            + f": {', '.join(files[:8])}" + (f" and {len(files) - 8} more" if len(files) > 8 else ""))


def look(host: Host, config: Dict[str, Any], repo: Dict[str, Any], prs: List[Dict[str, Any]], background_on: bool,
         pass_: Pass, posts: bool = True, forget: bool = True,
         log: Optional[Callable[[str], Any]] = None) -> List[str]:
    """The check of one repo. prs: [{number, head, base, lines, author, mine, draft}] (its open PRs; another's draft
    is not looked at, its record and comment are kept); background_on: background sessions run (a pass may be
    queued); pass_: the top's conflict pass (Pass); posts: gh posts as you there (else no comment is deleted);
    forget: drop the records of PRs not in `prs`; log(line): one events.log line. Returns what to say in
    actions.log. Without background sessions (automatic review off) it looks only while a conflict it said is still
    open (its comment goes when the conflict does). Its first look at a repo only notes what conflicts: a pass comes
    when main or the PR moves."""
    data, said = conflictrecord.load(host, config, repo["name"]), []
    if not background_on and not any(isinstance(kept, dict) and (kept.get("files") or kept.get("comment"))
                                     for kept in data.values()):
        return said
    if not any(pass_.wanted(pr) for pr in prs) \
            and not any(isinstance(kept, dict) and (kept.get("files") or kept.get("comment")) for kept in data.values()):
        return said                                    # off for every PR here, nothing said before: no clone, no fetch
    before, first = json.dumps(data, sort_keys=True), not data.get("_seen")
    if forget:
        numbers = {str(pr["number"]) for pr in prs}
        for key in [key for key in data if not key.startswith("_") and key not in numbers]:
            del data[key]
    default = default_branch(host, repo, data) if prs else None
    if prs and not any(pr.get("base") == default for pr in prs):   # renamed since? asked again, once per check
        data.pop("_default", None)
        default = default_branch(host, repo, data)
    candidates = [pr for pr in prs if pr.get("base") == default and not pr.get("draft")]   # a draft keeps its record
    said_before = lambda pr: (data.get(str(pr["number"])) or {}).get("files") or (data.get(str(pr["number"])) or {}).get("comment")  # noqa: E731
    others = [pr for pr in prs if pr.get("base") != default and said_before(pr)]
    for pr in others:                                  # its base changed: no longer ours to say
        said += gone(host, repo, data, pr, posts, pass_)
    if not candidates:
        if json.dumps(data, sort_keys=True) != before:
            conflictrecord.save(config, repo["name"], data)
        return said
    where = os.path.join(config["state_dir"], "checkouts", repo["name"])
    main = None
    if os.path.isdir(os.path.join(where, ".git")):
        git.use(where, repo)
        code, out, _ = git.run(where, "ls-remote", "origin", f"refs/heads/{default}", timeout=60)
        main = out.split()[0] if code == 0 and out.split() else None
        if main and all(((data.get(str(pr["number"])) or {}).get("main"), (data.get(str(pr["number"])) or {}).get("head"))
                        == (main, pr["head"]) for pr in candidates):
            if json.dumps(data, sort_keys=True) != before:
                conflictrecord.save(config, repo["name"], data)
            return said                               # nothing moved: no fetch
    where = clone.clone(host, config, repo)            # pr-watch's own clone, fetched; never yours
    git.use(where, repo)
    code, main, _ = git.run(where, "rev-parse", "--verify", "-q", f"refs/remotes/origin/{default}")
    if code or not main:                               # an empty repo: nothing to merge into
        return said
    data["_seen"] = True
    for pr in candidates:
        number, head = int(pr["number"]), pr["head"]
        old = data.get(str(number)) or {}
        if (old.get("main"), old.get("head")) == (main, head):
            if not old.get("files") and old.get("comment") and posts:   # its delete failed before: again
                said += gone(host, repo, data, pr, posts, pass_)
            continue
        files = trial(where, main, head) if have(where, head, number) else None
        if files is None:                             # not fetched, or git cannot tell: again once main or it moves
            data[str(number)] = dict(old, main=main, head=head)
            continue
        stamp = host.clock().strftime(STAMP)
        if not files:
            data[str(number)] = dict(old, main=main, head=head, files=[], at=stamp)
            if old.get("files") or old.get("comment"):
                said += gone(host, repo, data, pr, posts, pass_)
            continue
        base = git.run(where, "merge-base", main, head, timeout=60)[1] or main
        after, lines = merges_after(where, base, main, files), size_in(where, base, head, files)
        key = f"{head} {','.join(sorted(files))}"
        data[str(number)] = dict(old, main=main, head=head, base=base, files=files, after=after, lines=lines, at=stamp,
                                 author=pr.get("author"))
        if old.get("done") == key or first:
            data[str(number)]["done"] = key if not first else old.get("done")
            continue                                  # the same conflict on the same head: nothing new
        data[str(number)]["done"] = key
        decision = pass_.decide(dict(pr, lines=lines), {"head": head, "main": main, "files": files, "after": after})
        if decision is None:                          # Not reviewed: nothing at all
            continue
        line = f"PR {number} ({lines} lines): {event_text(files, after)}"
        if log:
            log(f"{repo['name']} {line} · review: {decision}")
        said.append(f"{repo['name']} PR {number}: {event_text(files, after)}: {decision}")
    if json.dumps(data, sort_keys=True) != before:
        conflictrecord.save(config, repo["name"], data)
    return said


def gone(host, repo, data, pr, posts, pass_):
    """The conflict of this PR is gone (or no longer against main): its comment deleted, your card's suggestions
    dropped, its pass taken off the queue. Changes data in place; returns what to say."""
    number = int(pr["number"])
    old, said = data.get(str(number)) or {}, []
    pass_.drop(pr)
    kept = dict(old, files=[], done=None, after=[])
    kept.pop("suggested", None)
    comment = old.get("comment") or {}
    if comment.get("id") and posts:
        try:
            conflictrecord.delete(host, repo, comment["id"])
            kept.pop("comment", None)
            said.append(f"{repo['name']} PR {number}: no conflict with main any more: suggestion comment deleted")
        except Exception as failure:
            said.append(f"{repo['name']} PR {number}: suggestion comment not deleted: {one_line(failure, 160)}")
    elif old.get("files"):
        said.append(f"{repo['name']} PR {number}: no conflict with main any more")
    data[str(number)] = kept
    return said
