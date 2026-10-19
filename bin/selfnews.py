"""What the watcher saw on a PR of yours since its last private review (bin/selfreview.py): a new PR, a push, an
edit of its title or description, a change of its ticket in Jira, or a change in a reference repo's file it read,
once each (news()), and what the dashboard's cards ask of a head without recording it (unseen()). Kept in the PR's
record ("pushSeen", "textSeen", "text", "ticketChanged", "refsChanged") and, for one never reviewed here, in
<state_dir>/self-review/<repo>/<pr>.seen.json: {"head"}."""
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from core.files import locked  # noqa: E402


def seen_path(config, repo_name, number):
    """The head the watcher last saw on a PR of yours never reviewed here: its first private review once per head."""
    return os.path.join(selfreview.folder(config, repo_name), f"{int(number)}.seen.json")


def news(config, repo, number, head, text=None):
    """The watcher saw `head` (and the title and description hashed to `text`) on a PR of yours: "new" once per head
    while it was never reviewed here (a new PR, or one open before this rule came: each gets its first private
    review), "pushed" once per head when it was reviewed here before at another head (a new push is reviewed again),
    "edited" once per text when it was reviewed at this head with another title or description (an edit is reviewed
    again, as a push), "ticket" once per mark when its ticket or the ticket's story changed in Jira since it was
    reviewed (bin/selfticket.py: a recheck reads the ticket again), "refs" once per mark when a reference repo's main
    changed a file it read since (bin/selfrefs.py: a short pass checks the change), else None. A record without its
    text takes this one, unchanged. Records what it saw, so the next check does not ask again."""
    path = selfreview.record_path(config, repo["name"], number)
    with locked(path):
        record = selfreview.read(config, repo["name"], number)
        if record and record.get("head"):
            if head.startswith(record["head"]):
                if text and record.get("text") == text and record.get("textSeen"):
                    record.pop("textSeen")                # edited back to the text reviewed: nothing to do
                    prwatch.write_json(path, record)
                if myprs.ticket_unqueued(record):         # its ticket changed since: one recheck per mark
                    record[myprs.TICKET_CHANGED]["queued"] = True
                    prwatch.write_json(path, record)
                    return "ticket"
                if myprs.refs_unqueued(record):           # a reference repo changed a file it read: one short pass
                    record[myprs.REFS_CHANGED]["queued"] = True
                    prwatch.write_json(path, record)
                    return "refs"
                if not text or record.get("text") == text or record.get("textSeen") == text:
                    return None
                if not record.get("text"):                # from before the hash was kept: unchanged
                    record["text"] = text
                    prwatch.write_json(path, record)
                    return None
                record["textSeen"] = text
                prwatch.write_json(path, record)
                return "edited"
        what = unseen(config, repo["name"], number, head)
        if what == "pushed":
            record["pushSeen"] = head
            prwatch.write_json(path, record)
        elif what == "new":
            prwatch.write_json(seen_path(config, repo["name"], number), {"head": head})
    return what


def unseen(config, repo_name, number, head):
    """What news() says of `head` alone, without recording it: "new", "pushed", "ticket", "refs" or None (the
    dashboard's cards ask)."""
    record = selfreview.read(config, repo_name, number)
    if record and record.get("head"):
        if head.startswith(record["head"]):
            return ("ticket" if myprs.ticket_unqueued(record)   # its ticket changed: starts by itself
                    else "refs" if myprs.refs_unqueued(record) else None)
        return None if record.get("pushSeen") == head else "pushed"
    try:
        with open(seen_path(config, repo_name, number)) as source:
            return None if (json.load(source) or {}).get("head") == head else "new"
    except (OSError, ValueError, AttributeError):
        return "new"
