#!/usr/bin/python3
"""A private review that holds after a rebase of your PR, pr-watch's own (review_after_rebase(), the review
bin/rebase/'s Auto-rebase and Rebase now are given) or yours (carried(): a push that bin/rebase/ finds changed no
patch): its record (bin/selfreview.py) moves to the new head when the patches are unchanged (carry()), or keeps what
pr-watch's rebase did so the next pass reads only what changed (rebased(); selfstart.after_rebase() says it at
self-start). move() is the record's move to a new head with no pass, also for a push of the work the review read
before it (bin/localreview.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core.clock import STAMP, clock  # noqa: E402
from core.files import locked, write_json  # noqa: E402
from core.log import log_action  # noqa: E402
from rebase import api as rebase  # noqa: E402

LOCALLY = "fixed locally"                              # a finding's mark: read in your checkout, not pushed (bin/localreview.py)
SENT = "the diff sent with the reply"                  # the record's "folder" of work read from your session's reply


def carry(top, config, repo, number, old, new, main, base, moved):
    """`new` was pushed for `old` with the PR's patches unchanged (git range-diff), on `main` (the commit of the base
    branch `base` it sits on): by pr-watch's Auto-rebase, or a rebase of yours (carried()). The review of `old`
    holds for `new`. The record moves there: same findings and marks, each line where main's changes put it
    (moved(path, line)), its link at the new head, "baseHead" `main`; the watcher sees the head it expects and queues
    nothing. Only a record of `old` moves (one of an older head still has its pass to come). Returns True when it
    moved. top: myprs' Top (top.py)."""
    path = top.record_path(config, repo["name"], number)
    with locked(path):
        record = top.read(config, repo["name"], number)
        if not record or not record.get("head") or not old.startswith(record["head"]):
            return False
        keep_read(record, new)
        record["baseHead"] = main                      # where the PR's commits start now: the next rebase's compare
        move(repo, record, new, lambda item: moved(item["file"], int(item["line"])),
             {"from": old, "main": main, "base": base})
        write_json(path, record)
    log_action(config["state_dir"], f"{repo['name']} PR {number}: private review of {old[:7]} carried over "
                                    f"to {new[:7]} (rebased on {base} {main[:7]}, patches unchanged): no new review")
    return True


def keep_read(record, new):
    """A rebase that changed no patch: what the review read in your checkout holds at `new`, its marks kept (the staged
    work is checked against `new` at once: bin/apppush/rebased.py). A diff your session sent for a finding on a file may
    not apply on `new`, and a record with no read has no marks to keep: those open again (drop_read())."""
    local = record.get("local")
    sent = local and local.get("folder") == SENT and any(
        isinstance(item, dict) and item.get("mark") == LOCALLY and item.get("file")
        for item in record.get("findings") or [])
    if local and not sent:
        local["head"] = new
    else:
        drop_read(record)


def drop_read(record):
    """What the review read of your local work is gone: each finding fixed locally is open again and the read goes."""
    for item in record.get("findings") or []:
        if isinstance(item, dict) and item.get("mark") == LOCALLY:
            item["mark"] = ""
            item.pop("why", None)
    record.pop("local", None)


def line_link(repo, head, path, line):
    """The line on GitHub at the head the pass read."""
    where = f"https://{repo['host']}/{repo['repo']}/blob/{head}/{path}"
    return where + (f"#L{line}" if line else "")


def move(repo, record, head, moved, carried):
    """The record holds for `head` with no pass: each finding's line (and each criterion's, "acs") where moved(item)
    puts it, its link at `head`; the rebase note goes, a full review of the old head ("fullHead") holds for `head` too
    (a recheck measures from it: bin/selfrecheck.py), and `carried` ({"from", …}) says how it came, with the time."""
    for item in (record.get("findings") or []) + (record.get("acs") or []):
        if not isinstance(item, dict) or not item.get("file"):
            continue
        if item.get("line"):
            try:
                item["line"] = moved(item) or item["line"]
            except Exception:                         # its old line stays: a link a little off beats none
                pass
        item["link"] = line_link(repo, head, item["file"], item.get("line") or 0)
    record.pop("rebase", None)
    if (record.get("fullHead") or record["head"]) == record["head"]:
        record["fullHead"] = head
    record.update(head=head, carried=dict(carried, at=clock().strftime(STAMP)))


def rebased(top, config, repo, number, result):
    """pr-watch's Auto-rebase pushed result["newHead"] for result["head"] with the patches changed (or not compared):
    the record of that head keeps what the rebase did, so the private review the push gets reads only what changed
    (selfstart.start_info()). Returns True when it was kept."""
    path = top.record_path(config, repo["name"], number)
    with locked(path):
        record = top.read(config, repo["name"], number)
        if not record or not record.get("head") or not result["head"].startswith(record["head"]):
            return False
        record["rebase"] = {"from": result["head"], "to": result["newHead"], "main": result["main"],
                            "base": result["base"], "oldBase": result.get("oldBase"), "patches": result["patches"]}
        write_json(path, record)
    return True


def review_after_rebase(top, config, repo, number, result, moved):
    """Its private review after pr-watch's push of a rebase (`result`: bin/rebase/'s, step 7): "carried" when the
    record moved to the new head (patches unchanged; moved(path, line): where main's changes put a line), "rebased"
    when it keeps what the rebase did for the next pass, None when there was none of the head the rebase read."""
    if result["patches"]:
        moved_there = carry(top, config, repo, number, result["head"], result["newHead"], result["main"],
                            result["base"], moved)
        return "carried" if moved_there else None
    return "rebased" if rebased(top, config, repo, number, result) else None


def due(record, head):
    """True when `head` is a push the review has not met: not its head, not one the watcher put in line already, not
    the one Auto-rebase pushed with the patches changed (it compared them: the pass reads only what changed)."""
    old = str(record.get("head") or "")
    return bool(old) and not head.startswith(old) and record.get("pushSeen") != head \
        and (record.get("rebase") or {}).get("to") != head


def carried(top, config, repo, number, head):
    """True when the push of `head` changed no patch of the PR (your own rebase by hand, or anyone's: bin/rebase/'s
    same_patches()) and its private review moved there, as after pr-watch's own Auto-rebase (carry()): no pass.
    Changed patches, a merge commit, or anything it cannot read (GitHub, the fetch, git): a push as always. GitHub and
    git are read before the record's lock is taken; carry() moves only a record still at the head compared."""
    record = top.read(config, repo["name"], number) or {}
    if not due(record, head):
        return False                                   # the usual case: no GitHub, no git
    old = record["head"]
    try:
        same = rebase.same_patches(top.host, config, repo, number, old, record.get("baseHead"), head)
    except Exception:                                  # GitHub, the fetch or git failed: a push as always
        return False
    if not same:
        return False
    clone, base, new_base = same
    return carry(top, config, repo, number, old, head, new_base, base,
                 lambda path, line: rebase.line_map(clone, old, head, path, line))
