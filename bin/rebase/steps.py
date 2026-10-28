"""One PR's rebase: the steps Auto-rebase (auto.py) takes for each PR of yours it tries, and so do Rebase now (now.py),
a PR built on another that moves with it (stack.py) and one whose base PR merged (basemerged.py). In a worktree of
pr-watch's own clone (never your checkout), at <state_dir>/checkouts/.rebase/<repo>-<PR>, removed after:
  1. your own checkout (repos[].folder) has unpushed commits on the branch or uncommitted changes in it: skipped
     (localbranch.py);
  2. a commit on the branch by someone else: skipped;
  3. git rebase on <main> (the sha of origin/<base>; with `upstream`, only its own commits after that one: git rebase
     --onto): a conflict is skipped (the files named);
  4. the repo's check command (repos[].auto_rebase.check, run with sh in the worktree; empty: none): a failure is
     skipped, its last lines kept for the card's details;
  5. push with --force-with-lease=<branch>:<the head it read>: a push made meanwhile is never overwritten (skipped,
     "pushed meanwhile"); then your local branch, when it sits clean at the old head, moves to the new one;
  6. one PR comment, for the PR's readers only (words.py): the main it is on and why (the PR whose merge moved it,
     with the new head and the old one; the PR it was built on that merged; or the PR it is built on that was
     rebased, and what that one is on now), whether the changes stayed the same (the files whose patches changed:
     git range-diff, rangediff.py) and the check, when one ran;
  7. its private review, by the top's review() (bin/myprs/selfcarry.py's review_after_rebase()), when it was of the head the
     rebase read: patches unchanged, the record moves to the new head (findings and marks kept, their lines moved
     with main's changes: linemap.py), so the watcher's next check sees the head it expects and queues nothing;
     patches changed (or not compared), the record keeps what the rebase did, and the private review the push gets
     reads only what changed.
"""
from __future__ import annotations

import os
import re
import shutil
import signal
import subprocess
import sys
from typing import Any, Callable, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from core.clock import STAMP  # noqa: E402
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from rebase import linemap, localbranch, rangediff, words  # noqa: E402

COPIES = ".rebase"                                     # <state_dir>/checkouts/.rebase/<repo>-<PR>: one rebase's worktree
CHECK_SECONDS = int(os.environ.get("PR_WATCH_REBASE_CHECK_SECONDS") or 1800)   # the check command at most
TAIL = 20                                              # the check's last lines kept for the card's details

Moved = Callable[[str, int], int]                      # where a line of a file at the old head is at the new one
# what became of the PR's private review after the push, from the top (bin/myprs/selfcarry.py's review_after_rebase()):
# review(config, repo, number, result, moved) -> "carried", "rebased" or None
Review = Callable[[Dict[str, Any], Dict[str, Any], int, Dict[str, Any], Moved], Optional[str]]


def check_command(repo):
    return str((repo.get("auto_rebase") or {}).get("check") or "").strip()


def run_check(command, where):
    """(failed, output) of the repo's check command, run with sh in `where`; one that runs past CHECK_SECONDS is
    stopped with everything it started (its own process group)."""
    proc = subprocess.Popen(["/bin/sh", "-c", command], cwd=where, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True, start_new_session=True)
    try:
        output = proc.communicate(timeout=CHECK_SECONDS)[0]
        return proc.returncode != 0, output
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except OSError:
            pass
        output = proc.communicate()[0]
        return True, f"{output or ''}\nstopped after {CHECK_SECONDS // 60} min"


def committer(where: str, repo: Dict[str, Any]) -> Dict[str, str]:
    """The committer the rebased commits get: your own git identity, else your login (a Mac without one)."""
    if git.run(where, "config", "user.email")[1]:
        return {}
    host = repo.get("host") or "github.com"
    return {"GIT_COMMITTER_NAME": repo["me"], "GIT_COMMITTER_EMAIL": f"{repo['me']}@users.noreply.{host}"}


def foreign(host, repo, number):
    """The logins (or emails) of commits on the PR by someone else: a commit whose GitHub author is another login, or
    one with no GitHub author whose email none of your commits there has."""
    commits = host.github.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/commits?per_page=100") or []
    people: List[Tuple[Any, Any]] = [((c.get("author") or {}).get("login"),
                                      ((c.get("commit") or {}).get("author") or {}).get("email"))
                                     for c in commits if isinstance(c, dict)]
    mine = {email for login, email in people if login == repo["me"] and email}
    return sorted({login or email for login, email in people
                   if (login and login != repo["me"]) or (not login and mine and email not in mine)})


def after_merge(where, main):
    """Why main is where it is ("#12 merged"), from its commit's subject, or None."""
    subject = git.run(where, "log", "-1", "--format=%s", main)[1]
    found = re.search(r"\(#(\d+)\)\s*$", subject) or re.search(r"Merge pull request #(\d+)", subject)
    return f"#{found.group(1)} merged" if found else None


def push(where, branch, head, repo):
    """(ok, why) of the push with lease; the credential is gh's, as the updater's fetch."""
    url = git.run(where, "remote", "get-url", "origin")[1]
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1" and not url.startswith(("/", "file://")):
        return False, "push skipped: origin is not a local folder (test sandbox)"
    code, out, err = git.run(where, "push", "--porcelain", f"--force-with-lease=refs/heads/{branch}:{head}",
                             "origin", f"HEAD:refs/heads/{branch}", timeout=300)
    if code == 0:
        return True, ""
    text = err + "\n" + out
    if "remote rejected" not in text and ("stale info" in text or "fetch first" in text or "[rejected]" in text):
        return False, "lease"                         # the branch is not at the head it read: someone pushed
    return False, one_line(err or out, 300)


def started(host: Host, main: str, head: str, base: str, upstream: Optional[str] = None,
            parent: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
    """A PR's result before its rebase did anything (results.py's fields)."""
    return {"main": main, "head": head, "base": base, "at": host.clock().strftime(STAMP),
            "newHead": None, "patches": None, "check": None, "detail": None, "upstream": upstream, "parent": parent}


def skipped(result: Dict[str, Any], why: str, text: str, detail: Optional[str] = None) -> Dict[str, Any]:
    """`result` as a skip: red on the card, "not rebased: <text>"."""
    return dict(result, state="skipped", why=why, text=f"not rebased: {text}", detail=detail)


def rebase_one(host: Host, config: Dict[str, Any], repo: Dict[str, Any], where: str, pr: Dict[str, Any], base: str,
               main: str, review: Review, upstream: Optional[str] = None,
               parent: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
    """Rebases one PR of yours (pr: {number, head, branch}) on `main` (the sha of origin/<base>) and pushes it; with
    `upstream`, only its own commits after that one (git rebase --onto). parent: why a PR built on another moved, for
    its comment ({"kind": "merged"|"moved"|"fixed", "number", …}: words.NOTES). review: its private review after the
    push (step 7). Returns its result."""
    number, head, branch = pr["number"], pr["head"], pr["branch"]
    result = started(host, main, head, base, upstream, parent)

    def skip(why, text, detail=None):
        return skipped(result, why, text, detail)
    problem = localbranch.problem(repo, where, branch, head)
    if problem:
        return skip(*problem)
    others = foreign(host, repo, number)
    if others:
        return skip("foreign", f"the branch has commits by {', '.join(others[:3])}")
    copy = os.path.join(config["state_dir"], "checkouts", COPIES, f"{repo['name']}-{int(number)}")
    drop(where, copy)
    os.makedirs(os.path.dirname(copy), exist_ok=True)
    try:
        git.must(where, "worktree", "add", "--quiet", "--detach", copy, head)
        env = committer(copy, repo)
        result["oldBase"] = upstream or git.must(copy, "merge-base", head, main)
        code, out, err = git.run(copy, "rebase", "--quiet", *(("--onto", main, upstream) if upstream else (main,)),
                                 env=env)
        if code:
            files = git.run(copy, "diff", "--name-only", "--diff-filter=U")[1].split()
            git.run(copy, "rebase", "--abort")
            if not files:                             # not a conflict: signing, a hook, a fetch that failed
                return skip("rebase", f"the rebase failed: {one_line(err or out, 200)}",
                            detail=one_line(err or out, 600))
            return dict(skip("conflicts", words.conflict_text(base, main, files, parent)), files=files[:20])
        return finish(host, config, repo, where, copy, pr, result, review)
    finally:
        drop(where, copy)


def finish(host: Host, config: Dict[str, Any], repo: Dict[str, Any], where: str, copy: str, pr: Dict[str, Any],
           result: Dict[str, Any], review: Review) -> Dict[str, Any]:
    """The steps of a rebase that went through, in the worktree `copy` (rebase_one()'s steps 4 to 7): the repo's check,
    range-diff, the push with a lease, the PR comment and its private review. `result` is started()'s with "oldBase"
    set; returns the final result."""
    number, head, branch = pr["number"], pr["head"], pr["branch"]
    main, old_base, parent = result["main"], result["oldBase"], result["parent"]

    def skip(why, text, detail=None):
        return skipped(result, why, text, detail)
    new = git.must(copy, "rev-parse", "HEAD")
    check = check_command(repo)
    if check:
        failed, output = run_check(check, copy)
        if failed:
            tail = "\n".join(output.strip().splitlines()[-TAIL:])
            return skip("check", f"the check failed ({check})", detail=tail or None)
    same, changed = rangediff.compare(git.run, copy, old_base, head, main, new)
    result.update(newHead=new, patches=same, changedFiles=changed, check="passed" if check else None,
                  after=None if parent else after_merge(copy, main))
    ok, why = push(copy, branch, head, repo)
    if not ok:
        return skip("lease", "pushed meanwhile: the branch moved on GitHub, nothing was overwritten") \
            if why == "lease" else skip("push", f"the push failed: {why}")
    result = dict(result, state="rebased", why=None, local=localbranch.follow(repo, branch, head, new))
    try:
        words.comment(host, repo, number, result, check)
    except Exception as failure:                      # pushed: the comment is only a note
        result["detail"] = f"the PR comment was not posted: {one_line(failure, 200)}"
    try:
        result["review"] = review(config, repo, number, result,
                                  lambda path, line: linemap.line_map(where, head, new, path, line))
    except Exception as failure:                      # pushed: the push gets its private review as any push
        result["detail"] = f"the private review was not carried over: {one_line(failure, 200)}"
    return dict(result, text=words.card_text(result))


def drop(where, copy):
    git.run(where, "worktree", "remove", "--force", copy, timeout=60)
    shutil.rmtree(copy, ignore_errors=True)
    git.run(where, "worktree", "prune", timeout=60)
