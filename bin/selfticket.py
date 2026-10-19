"""The tickets of your reviewed PRs, read with My tickets' Jira read at each check (bin/ticketread.py): for each open
PR of yours whose private review read a ticket, Jira's print of it and of its story now, compared with the print the
review kept (bin/myprs/ticketchange.py). A change marks the review out of date ("API-4816 edited"): the card says so,
and the next check queues one recheck (bin/selfnews.py). Edited back as it was: the mark goes. A review from before
this check kept no print: it takes the ticket as it is now, with no mark. One Jira search for every key; a failure
goes to the Errors panel (source "Jira") and marks nothing."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import cardread  # noqa: E402
from core import jira, log  # noqa: E402
from core.files import locked  # noqa: E402
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402

SOURCE, FAILED = "Jira", "The check of your PRs' tickets failed"
AGAIN = "Your PRs keep their private reviews as they are; the next check reads Jira again."


def reviewed(config):
    """[(repo name, number, record)] of your open PRs on the last check's cards whose private review read a ticket."""
    open_now = cardread.load(config)["repos"]
    found = []
    for repo in config.get("repos") or []:
        for pr in (open_now.get(repo["name"]) or {}).get("mine") or []:
            record = selfreview.read(config, repo["name"], pr["number"])
            if record and record.get("ticket"):
                found.append((repo["name"], pr["number"], record))
    return found


def check(host, config):
    """Each reviewed PR's ticket compared with Jira now: a change marked, one edited back unmarked. Never raises."""
    site = jira.site_of(config)
    if not site or not host.jira.login(site):
        return
    try:
        found = reviewed(config)
        keys = sorted({key for *_, record in found for key in (record.get(myprs.TICKET_READ) or {}).get("keys") or {}})
        now = myprs.ticket_prints(host, site, keys) if keys else {}
        for name, number, record in found:
            mark(host, config, site, name, number, record, now)
    except Exception as failure:                          # Jira down, the login refused, a full disk
        host.report(SOURCE, "warning" if isinstance(failure, jira.Failed) else "error",
                    f"{FAILED}: {log.one_line(failure, 200)}", fix_hint=AGAIN, state_dir=config["state_dir"],
                    recovers=True)
        return
    host.recovered(SOURCE, FAILED, state_dir=config["state_dir"], prefix=True)


def mark(host, config, site, name, number, record, now):
    """One PR's record: its print taken when it has none, else marked with what changed (or unmarked: none did)."""
    read = record.get(myprs.TICKET_READ)
    if not read:
        taken = myprs.ticket_snapshot(host, site, record["ticket"], host.clock().strftime(prwatch.STAMP))
        if taken:
            write(config, name, number, record, lambda fresh: fresh.setdefault(myprs.TICKET_READ, taken))
        return
    say = myprs.ticket_changes(read, now)
    if myprs.ticket_spent(record):                        # its recheck ended with no new print: queue another one
        write(config, name, number, record, lambda fresh: (fresh.get(myprs.TICKET_CHANGED) or {}).pop("queued", None))
        record = selfreview.read(config, name, number) or record
    if say == myprs.ticket_words(record) or not say and not myprs.ticket_marked(record):
        return
    if write(config, name, number, record, lambda fresh: changed(host, fresh, say)) and say:
        host.log(config["state_dir"], f"{name} PR {number}: {say} since its private review: a recheck goes in line "
                                      "at the next check")


def changed(host, record, say):
    """The record marked with `say` (a recheck queued for an earlier mark stays queued), or unmarked for none."""
    if not say:
        record.pop(myprs.TICKET_CHANGED, None)
        return
    queued = (record.get(myprs.TICKET_CHANGED) or {}).get("queued")
    record[myprs.TICKET_CHANGED] = {"say": say, "at": host.clock().strftime(prwatch.STAMP),
                                    **({"queued": True} if queued else {})}


def write(config, name, number, record, change):
    """change(record) applied to the record as it is now, under its lock, when it is still of the same review (a pass
    may have ended meanwhile). True when written."""
    path = selfreview.record_path(config, name, number)
    with locked(path):
        fresh = selfreview.read(config, name, number)
        if not fresh or fresh.get("reviewedAt") != record.get("reviewedAt") or fresh.get("head") != record.get("head"):
            return False
        change(fresh)
        prwatch.write_json(path, fresh)
    return True
