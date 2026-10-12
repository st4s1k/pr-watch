"""Auto-rebase and your own checkout (repos[].folder, when set): what in it forbids a push of a PR's branch, and, after
a push, your local branch moved to the rebased head when it is safe. Nothing else in your folder is touched.

Forbids a push (problem): your local branch has commits not on GitHub, a checkout of it has uncommitted changes, or
you are rebasing it. Moved after a push (follow): your local branch sits at the head the rebase read, every checkout
of it is clean and no rebase of it runs (checked again after the fetch); the new head is fetched from origin (as a
fetch of yours would), then a checkout of the branch is moved with git reset --keep, a branch no checkout holds with
git update-ref (only if it is still at the old head). Anything else: left alone. Runs git with your own git settings (never pr-watch's credential helper)."""
import os
import subprocess
from typing import Any, Dict, Optional, Tuple


def run(where, *args, timeout=60):
    """(return code, output) of one git command in `where`, with your own git settings. A commit pr-watch's partial
    clone lacks is never fetched to answer it (GIT_NO_LAZY_FETCH): one that is not there is not on GitHub's branch."""
    try:
        done = subprocess.run(["git", "-C", where, *args], capture_output=True, text=True, timeout=timeout,
                              env=dict(os.environ, GIT_NO_LAZY_FETCH="1"))
    except (subprocess.TimeoutExpired, OSError):
        return 124, ""
    return done.returncode, done.stdout.strip()


def folder_of(repo: Dict[str, Any]) -> Optional[str]:
    folder = os.path.expanduser(repo.get("folder") or "")
    return folder if folder and os.path.isdir(folder) else None


def tip(folder: str, branch: str) -> Optional[str]:
    code, sha = run(folder, "rev-parse", "--verify", "-q", f"refs/heads/{branch}")
    return sha if code == 0 and sha else None


def worktrees(folder):
    """[(worktree, its branch ref or None)] of your folder."""
    code, listing = run(folder, "worktree", "list", "--porcelain")
    found = []
    for line in (listing.splitlines() if code == 0 else []):
        if line.startswith("worktree "):
            found.append((line[len("worktree "):], None))
        elif line.startswith("branch ") and found:
            found[-1] = (found[-1][0], line[len("branch "):])
    return found


def checkouts(folder, branch):
    """The worktrees of your folder that have this branch checked out."""
    return [place for place, ref in worktrees(folder) if ref == f"refs/heads/{branch}"]


def rebasing(folder, branch):
    """True while a rebase of this branch of yours runs in a worktree (its HEAD is detached then)."""
    for place, _ in worktrees(folder):
        for state in ("rebase-merge", "rebase-apply"):
            code, path = run(place, "rev-parse", "--git-path", f"{state}/head-name")
            try:
                with open(os.path.join(place, path) if code == 0 else "") as name:
                    if name.read().strip() == f"refs/heads/{branch}":
                        return True
            except OSError:
                pass
    return False


def dirty(places):
    return any(run(place, "status", "--porcelain", "--untracked-files=no") != (0, "") for place in places)


def problem(repo: Dict[str, Any], where: str, branch: str, head: str) -> Optional[Tuple[str, str]]:
    """(why, text) when your own checkout forbids a push of this branch, else None. where: pr-watch's clone, which
    has every commit on GitHub: a local tip it lacks, or one that is not in the PR's head, has commits not there."""
    folder = folder_of(repo)
    if not folder:
        return None
    local = tip(folder, branch)
    if local and local != head and run(where, "merge-base", "--is-ancestor", local, head)[0] != 0:
        return "unpushed", f"your local branch {branch} has commits not on GitHub"
    if dirty(checkouts(folder, branch)):
        return "dirty", f"your checkout of {branch} has uncommitted changes"
    if rebasing(folder, branch):
        return "dirty", f"you are rebasing {branch} in your checkout"
    return None


def untouched(folder, branch, old):
    """Your branch sits at `old`, no checkout of it has uncommitted changes and no rebase of it runs: the checkouts."""
    places = checkouts(folder, branch)
    return None if tip(folder, branch) != old or dirty(places) or rebasing(folder, branch) else places


def follow(repo, branch, old, new):
    """After the push of `new` over `old`: "moved" when your local branch went to the new head, else None."""
    folder = folder_of(repo)
    if not folder or untouched(folder, branch, old) is None:
        return None
    if run(folder, "fetch", "--quiet", "--no-tags", "origin", f"refs/heads/{branch}", timeout=120)[0] \
            or run(folder, "rev-parse", "FETCH_HEAD")[1] != new:
        return None                                    # origin is not where it was pushed, or moved again
    places = untouched(folder, branch, old)            # again: you may have worked on it during the fetch
    if places is None:
        return None
    if places:
        code = run(places[0], "reset", "--quiet", "--keep", new)[0]
    else:
        code = run(folder, "update-ref", "-m", "pr-watch Auto-rebase: the rebased head", f"refs/heads/{branch}",
                   new, old)[0]
    return "moved" if code == 0 else None
