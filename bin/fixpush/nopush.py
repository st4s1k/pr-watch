"""Auto-push, a fix that is no commit (2026-10-26, trading #201: the PR's description): when every finding is settled
and the diff your session sent for the review's read holds only files outside the repo, no push can ever carry the
work, so the findings fixed locally are done at once and your session is told once to apply it itself (settle()).
pr-watch writes nothing to GitHub."""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devtell  # noqa: E402
import localreview  # noqa: E402
import prwatch  # noqa: E402
import pushready  # noqa: E402
import selfreview  # noqa: E402
from core.files import locked  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from settle import api as settle_api  # noqa: E402
from thread import api as thread  # noqa: E402


def on_this_mac(path):
    """True when a diff's path (its first "/" lost) is a file on this Mac by its absolute path, or was one: its first
    two folders exist ("/private/tmp"), as the folders of a scratchpad do after the session deleted its file. A path
    of the repo ("src/a.py", "bin/a.py") has no second folder at the root."""
    absolute = "/" + path.lstrip("/")
    return os.path.isfile(absolute) or os.path.isdir("/".join(absolute.split("/")[:3])) and absolute.count("/") > 2


def outside_repo(record):
    """True when the diff your session sent (no folder of the repo was read) names only files on this Mac by their
    absolute path, as a description written in its scratchpad does; a path of the repo does not."""
    local = record["local"]
    return local.get("folder") == localreview.SENT and bool(local.get("lines")) \
        and all(on_this_mac(path) for path in local["lines"]) \
        and not any(isinstance(item, dict) and item.get("local") for item in record.get("findings") or [])


def settle(config, repo_name, number, record, now, tell=True):
    """True when the work the review read needs no push: every finding is settled and only findings are fixed locally
    (a comment's fix or a handed change waits for its push), the read is of files outside the repo. The findings fixed
    locally are done, the read goes (that is the guard against doing it twice), and your session is told once
    (tell: its Auto-push is on, else the Post step is your user's)."""
    state_dir = config["state_dir"]
    if not outside_repo(record):
        return False
    ids, why = pushready.settled(config, repo_name, number, record)
    fixed = {str(item.get("id")) for item in record.get("findings") or []
             if isinstance(item, dict) and item.get("mark") == selfreview.LOCALLY}
    if why or not ids or set(ids) - fixed or localreview.unanswered(config, repo_name, number, record):
        return False
    path = selfreview.record_path(config, repo_name, number)
    with locked(path):
        kept = selfreview.read(config, repo_name, number) or {}
        if kept.get("head") != record["head"] or kept.get("local") != record["local"]:
            return False                               # read again meanwhile: the next turn decides
        kept.pop("local")
        done = localreview.mark_done(kept.get("findings"))
        prwatch.write_json(path, kept)
    settle_api.closed(state_dir, repo_name, number, done, "done")
    prwatch.log_action(state_dir, f"{repo_name} PR {number}: {', '.join(done)} done with no push: the local work "
                                  f"changes no file of the repo" + ("; your session is told to apply it itself" if tell
                                                                    else ""))
    if tell:
        thread.say(state_dir, repo_name, number, thread.PR_WATCH, thread.YOU, done,
                   fixpush.nothing_to_push(devtell.ctl("post-replies", repo_name, number)), now, kind=thread.PUSH)
    return True
