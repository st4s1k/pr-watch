"""A pass's own folder (background.own_copy()) starts at its PR's head, so Read and Grep there show the PR's files. The
fetch of pr-watch's clone moves only origin's branches, never the clone's own commit: a folder made there would hold
the files of the day the clone was made (a review read b137ffa, a main 12 days old, for a PR at 3e9589c). The head is
fetched from refs/pull/<n>/head (core/git.py's fetch_head(), as checks-start and the conflict pass do); when it cannot
be, the folder starts at origin's main, and the pass's start lines say its files are not the PR's (say())."""
import os
import shutil
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from refs import api as refs  # noqa: E402
from core import git  # noqa: E402


def start_point(clone, number, auth):
    """Where PR `number`'s pass folder starts in pr-watch's clone: its head, fetched now; else origin's main (a head
    that cannot be fetched: a host that refuses refs/pull, no answer); else the clone's own commit."""
    if git.fetch_head(clone, number, auth):
        return git.pr_ref(number)
    try:
        return "refs/remotes/origin/" + refs.default_branch(clone)
    except RuntimeError:                                  # no main or master fetched here
        return "HEAD"


def add(clone, path, commit, auth):
    """git worktree add of `commit` at `path` in pr-watch's clone: True when made. A clone made without file contents
    (--filter=blob:none) fetches them as it checks them out, with gh's login for an https origin (auth)."""
    made = git.run(clone, "worktree", "add", "--quiet", "--detach", path, commit, env=auth)[0] == 0
    if not made:
        shutil.rmtree(path, ignore_errors=True)
    return made


def make(clone, repo, number, path, head=None):
    """PR `number`'s pass folder at `path`: at `head` (a reopened session's, the head it reviewed: fetched when the
    clone lacks it), else at start_point(). True when made."""
    try:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        auth = git.credentials(clone, repo)               # an https origin: gh's login
        git.run(clone, "worktree", "unlock", path)        # an add stopped halfway keeps its path locked
        git.run(clone, "worktree", "prune")               # a folder gone: its path free again
        if head and (add(clone, path, head, auth) or git.fetch(clone, head, auth) and add(clone, path, head, auth)):
            return True
        return add(clone, path, start_point(clone, number, auth), auth)
    except OSError:                                       # no git
        return False


def line(folder, head, number):
    """The start lines' word on the folder a pass works in: at the PR's `head`, or at which commit and how to read the
    PR's own files."""
    try:
        at = git.text(folder, "rev-parse", "HEAD")
    except (RuntimeError, OSError):
        at = ""
    if at == head:
        return f"folder: {folder}, at the PR's head {head[:7]}, so Read and Grep there show the PR's files"
    return (f"folder: {folder}, at {at[:7] or 'no commit'}, not the PR's head {head[:7]}, so Read and Grep there show "
            f"other files than the PR's. Read the PR's changes with gh pr diff {int(number)}")


def record_of(config, repo, number, session):
    """The record of the pass of `session` on PR `number` (background's sessions.json); {} for another session's, or
    a pass run by hand."""
    import background                                     # it makes the folders with make(): imported when asked
    record = background.load(background.home(config, "sessions.json"), {}).get(
        background.session_name(repo["name"], number)) or {}
    return record if session and record.get("session") == session else {}


def short_folder(config, repo, number, session, kind):
    """The folder a short pass of `kind` (bin/shortpasses/) works in: its own copy of pr-watch's clone, or the clone;
    never yours."""
    import background
    record = record_of(config, repo, number, session)
    found = background.folder_of(config, record) if record.get(kind) else None
    return found if found and found != repo.get("folder") else os.path.join(config["state_dir"], "checkouts",
                                                                           repo["name"])


def say(config, repo, number, session, head):
    """Prints line() for the folder the pass of `session` works in; nothing for a pass run by hand."""
    import background
    record = record_of(config, repo, number, session)
    if record:
        print(line(background.folder_of(config, record), head, number))
