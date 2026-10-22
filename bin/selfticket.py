"""The tickets of your reviewed PRs, read with My tickets' Jira read at each check (bin/ticketread.py): for each open
PR of yours whose private review read a ticket, Jira's print of it and of its story now, compared with the print the
review kept (bin/myprs/ticketchange.py). A change marks the review out of date ("ABC-123 edited"): the card says so,
and the next check queues one recheck (bin/selfnews.py). Edited back as it was: the mark goes. A review from before
this check kept no print: it takes the ticket as it is now, with no mark. A decision added to the story since the
review (bin/tickets/decisions.py) marks it the same way ("ABC-123 decision added"), and each decision the review
found the newer architecture against becomes a question for the architect. One Jira search for every key; a failure
goes to the Errors panel (source "Jira") and marks nothing."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import jira, log  # noqa: E402
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from tickets import api as tickets  # noqa: E402

SOURCE, FAILED = "Jira", "The check of your PRs' tickets failed"
AGAIN = "Your PRs keep their private reviews as they are; the next check reads Jira again."


def check(host, config):
    """Each reviewed PR's ticket compared with Jira now: a change marked, one edited back unmarked. Never raises."""
    site = jira.site_of(config)
    if not site or not host.jira.login(site):
        return
    try:
        found = selfreview.open_records(config, lambda record: bool(record.get("ticket")))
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
            selfreview.update_same(config, name, number, record,
                                   lambda fresh: fresh.setdefault(myprs.TICKET_READ, taken))
        return
    say = ", ".join(part for part in (myprs.ticket_changes(read, now), decided(config, record, read)) if part)
    ask_architect(host, config, name, number, record)
    if myprs.ticket_spent(record):                        # its recheck ended with no new print: queue another one
        selfreview.update_same(config, name, number, record,
                               lambda fresh: (fresh.get(myprs.TICKET_CHANGED) or {}).pop("queued", None))
        record = selfreview.read(config, name, number) or record
    if say == myprs.ticket_words(record) or not say and not myprs.ticket_marked(record):
        return
    if selfreview.update_same(config, name, number, record, lambda fresh: changed(host, fresh, say)) and say:
        host.log(config["state_dir"], f"{name} PR {number}: {say} since its private review: a recheck goes in line "
                                      "at the next check")


def decided(config, record, read):
    """"<KEY> decision added" while the story's decisions (bin/tickets/decisions.py) are not the ones the review
    read; "" when they are."""
    now = tickets.decisions_print(config["state_dir"], record["ticket"])
    return f"{record['ticket']} decision added" if now and now != read.get("decisions") else ""


def ask_architect(host, config, name, number, record):
    """Each decision the review found the newer architecture against: a question for the architect, once."""
    try:
        tickets.decisions_against(config["state_dir"], record["ticket"], name, number, record.get("decisions"),
                                  host.clock())
    except ValueError as wrong:                           # its words broke a rule: the review's verdict still says it
        host.log(config["state_dir"], f"{name} PR {number}: no question for the architect: {wrong}")


def changed(host, record, say):
    """The record marked with `say` (a recheck queued for an earlier mark stays queued), or unmarked for none."""
    if not say:
        record.pop(myprs.TICKET_CHANGED, None)
        return
    queued = (record.get(myprs.TICKET_CHANGED) or {}).get("queued")
    record[myprs.TICKET_CHANGED] = {"say": say, "at": host.clock().strftime(prwatch.STAMP),
                                    **({"queued": True} if queued else {})}
