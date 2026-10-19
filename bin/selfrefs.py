#!/usr/bin/python3
"""The reference-repo files of your reviewed PRs, read at each check in a process of its own (the check goes on at once:
a fetch of a repo may take a minute): for each open PR of yours whose private review read files of the reference
repos (bin/myprs/refschange.py), the repos fetched (bin/refs/) and the commit each file was read at compared with their
main now. A change to a read file marks the review out of date ("architecture changed"): the card says so, and the next
check queues one short pass on the change (bin/selfnews.py). Changed back: the mark goes. A change to other files marks
nothing, and with no reference repos set nothing runs. No PR holding reads: no fetch. A failure goes to the Errors
panel (source "reference repos") and marks nothing.

Why: the maintainer, 2026-10-19: a PR is ready only when it satisfies "the latest status quo, architecture + ticket +
slack + jira corrections"."""
import os
import subprocess
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import log  # noqa: E402
from core.files import held  # noqa: E402
from myprs import api as myprs  # noqa: E402
from refs import api as refs  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402

SOURCE, FAILED = "reference repos", "The check of your PRs' reference repos failed"
AGAIN = "Your PRs keep their private reviews as they are; the next check fetches the reference repos again."
SCRIPT = os.path.abspath(__file__)
LOCK = "selfrefs.lock"                                 # one check at a time: a slow fetch is not started twice


def register(host):
    """After each check, this one in a process of its own, when reference repos are set."""
    host.on("check", lambda config, state_dir, at: launch() if config.get("reference_repos") else None)


def launch():
    """`selfrefs.py check`, detached: it outlives the check that started it."""
    subprocess.Popen([sys.executable, "-B", SCRIPT, "check"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                     stderr=subprocess.DEVNULL, start_new_session=True)


def check(host, config):
    """Each reviewed PR's reads compared with the reference repos' main now: a change marked, one changed back
    unmarked. Never raises."""
    if not config.get("reference_repos"):
        return
    found = selfreview.open_records(config, lambda record: bool(record.get(myprs.REFS_READ)))
    if not found:
        return
    try:
        refs.sync(host, config)
        tips = {record["name"]: record["sha"] for record in refs.status(config) if record["sha"]}
        for name, number, record in found:
            mark(host, config, tips, name, number, record)
    except Exception as failure:                          # git failed, a full disk
        host.report(SOURCE, "error", f"{FAILED}: {log.one_line(failure, 200)}", fix_hint=AGAIN,
                    state_dir=config["state_dir"], recovers=True)
        return
    host.recovered(SOURCE, FAILED, state_dir=config["state_dir"], prefix=True)


def mark(host, config, tips, name, number, record):
    """One PR's record: marked with the repos whose read files changed (or unmarked: none did)."""
    repos = myprs.refs_changes(record[myprs.REFS_READ], tips,
                               lambda repo, since, paths: refs.changed(config, repo, since, paths))
    if myprs.refs_spent(record):                          # a pass ended without checking it: queue another one
        selfreview.update_same(config, name, number, record,
                               lambda fresh: (fresh.get(myprs.REFS_CHANGED) or {}).pop("queued", None))
        record = selfreview.read(config, name, number) or record
    say = myprs.refs_say(repos)
    if repos == myprs.refs_repos(record):                 # the same repos at the same commits: nothing to change
        return
    if selfreview.update_same(config, name, number, record, lambda fresh: changed(host, fresh, repos)) and say:
        host.log(config["state_dir"], f"{name} PR {number}: {say} since its private review: a short pass goes in line "
                                      "at the next check")


def changed(host, record, repos):
    """The record marked with `repos` (a short pass queued for an earlier mark stays queued), or unmarked for none."""
    if not repos:
        record.pop(myprs.REFS_CHANGED, None)
        return
    queued = (record.get(myprs.REFS_CHANGED) or {}).get("queued")
    record[myprs.REFS_CHANGED] = {"say": myprs.refs_say(repos), "repos": repos,
                                  "at": host.clock().strftime(prwatch.STAMP), **({"queued": True} if queued else {})}


def main():
    if sys.argv[1:] != ["check"]:
        sys.exit(__doc__)
    config = prwatch.load()
    with held(os.path.join(config["state_dir"], LOCK)) as mine:
        if mine:
            check(prwatch.HOST, config)


if __name__ == "__main__":
    main()
