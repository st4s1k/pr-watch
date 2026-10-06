#!/usr/bin/python3
"""A private review that holds after a rebase of your PR, pr-watch's own (bin/rebase.py) or yours (bin/pushcarry.py):
its record (bin/selfreview.py) moves to the new head when the patches are unchanged (carry()), or keeps what
pr-watch's rebase did so the next pass reads only what changed (rebased(); selfstart.after_rebase() says it at
self-start). move() is the record's move to a new head with no pass, also for a push of the work the review read
before it (bin/localreview.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from filelock import locked  # noqa: E402


def carry(config, repo, number, old, new, main, base, moved):
    """`new` was pushed for `old` with the PR's patches unchanged (git range-diff), on `main` (the commit of the base
    branch `base` it sits on): by pr-watch's Auto-rebase, or a rebase of yours (bin/pushcarry.py). The review of `old`
    holds for `new`. The record moves there: same findings and marks, each line where main's changes put it
    (moved(path, line)), its link at the new head, "baseHead" `main`; the watcher sees the head it expects and queues
    nothing. Only a record of `old` moves (one of an older head still has its pass to come). Returns True when it
    moved."""
    path = selfreview.record_path(config, repo["name"], number)
    with locked(path):
        record = selfreview.read(config, repo["name"], number)
        if not record or not record.get("head") or not old.startswith(record["head"]):
            return False
        for item in record.get("findings") or []:      # what the review read in your checkout was against `old`
            if isinstance(item, dict) and item.get("mark") == selfreview.LOCALLY:
                item["mark"] = ""
                item.pop("why", None)
        record.pop("local", None)
        record["baseHead"] = main                      # where the PR's commits start now: the next rebase's compare
        move(repo, record, new, lambda item: moved(item["file"], int(item["line"])),
             {"from": old, "main": main, "base": base})
        prwatch.write_json(path, record)
    prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: private review of {old[:7]} carried over "
                       f"to {new[:7]} (rebased on {base} {main[:7]}, patches unchanged): no new review")
    return True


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
        item["link"] = selfreview.line_link(repo, head, item["file"], item.get("line") or 0)
    record.pop("rebase", None)
    if (record.get("fullHead") or record["head"]) == record["head"]:
        record["fullHead"] = head
    record.update(head=head, carried=dict(carried, at=prwatch.clock().strftime(prwatch.STAMP)))


def rebased(config, repo, number, result):
    """pr-watch's Auto-rebase pushed result["newHead"] for result["head"] with the patches changed (or not compared):
    the record of that head keeps what the rebase did, so the private review the push gets reads only what changed
    (selfstart.start_info()). Returns True when it was kept."""
    path = selfreview.record_path(config, repo["name"], number)
    with locked(path):
        record = selfreview.read(config, repo["name"], number)
        if not record or not record.get("head") or not result["head"].startswith(record["head"]):
            return False
        record["rebase"] = {"from": result["head"], "to": result["newHead"], "main": result["main"],
                            "base": result["base"], "oldBase": result.get("oldBase"), "patches": result["patches"]}
        prwatch.write_json(path, record)
    return True
