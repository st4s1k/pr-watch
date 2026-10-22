"""What a finished private pass of your PR found, for Activity's numbers of the week (bin/activity/modelweek.py): one
"found" line in sessions.log (bin/reviews/history.py found()) with the head it reviewed, its new findings, and how many
of them the PR's code pass before it missed: the latest that recorded its review, whatever moved the record since (an
Auto-rebase carried it to a new head, the answering review read a push). Missed: a new finding on a file the PR did
not change since the head that pass reviewed (git diff --name-only in the pass's folder: a rebase's changes from main
count as changed, the safe side), so that pass read the same code and did not raise it; at the same head, every new
finding on a file. A finding about the title or description counts
as found, never as missed, and a description-only pass is never the pass before (it reads no code). When git cannot
tell (a head it does not have), the misses are unknown and the line names no pass before. Only a pass that recorded
its review writes one (not one ended with --none: the record is still the pass before's). Only private passes record
their findings: a review of someone else's PR posts them on GitHub, and PR Watch does not count them.

Why: a cheaper model is judged by what it misses; a recheck that misses shows as a later pass's new finding on code
it had read.
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import git  # noqa: E402
from reviews import api as reviews  # noqa: E402
from myprs import api as myprs  # noqa: E402
import selfreview  # noqa: E402

READS_CODE = {reviews.PRIVATE_KINDS["full"], reviews.PRIVATE_KINDS["recheck"]}   # the private passes that read code


def before(config, record):
    """The PR's latest pass before the pass of `record` (its sessions.json record) that reads code and recorded its
    review (its "found" line: "reviewed", its head), from sessions.log; None when none did (its first, or from
    before)."""
    found = None
    for row in reviews.session_book(config):
        if row.get("session") == record.get("session"):
            break
        if row.get("kind") in READS_CODE and row.get("repo") == record.get("repo") \
                and str(row.get("pr")) == str(record.get("pr")) and row.get("reviewed"):
            found = row
    return found


def missed(new, since, head, where):
    """How many of the new findings were on a file unchanged from `since` to `head` (git in `where`); None when git
    cannot tell."""
    files = [item["file"] for item in new if item.get("file")]
    if not files:
        return 0
    if not (since and head):
        return None
    if since == head:
        return len(files)
    if not (where and os.path.isdir(where)):
        return None
    code, out, _ = git.run(where, "diff", "--name-only", since, head, timeout=30)
    if code:
        return None
    changed = set(out.splitlines())
    return sum(1 for file in files if file not in changed)


def record(config, ended):
    """`ended`: the sessions.json record of a private pass that just ended (background.ended()). Never raises: the
    numbers must not stop a pass's end."""
    try:
        review = selfreview.read(config, ended.get("repo"), ended.get("pr")) or {}
        if review.get(myprs.REFS_ONLY):
            return                                     # a short pass on a reference repo's change read no code
        if str(review.get("reviewedAt") or "") < str(ended.get("startedAt") or "~"):
            return                                     # it recorded nothing (--none): the record is an earlier pass's
        new = [item for item in review.get("findings") or [] if isinstance(item, dict) and item.get("since") == "new"]
        earlier = before(config, ended)
        misses = missed(new, earlier["reviewed"], review.get("head"), ended.get("where")) if earlier else None
        reviews.pass_found(config, ended.get("session"), review.get("head"), len(new), misses,
                           earlier.get("session") if earlier and misses is not None else None)
    except Exception:                                  # a record or a log that does not read: nothing counted
        pass
