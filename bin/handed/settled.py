"""Where each handed change stands, for Auto-push (bin/pushready.py) and the push seen (bin/pushseen.py), as a
teammate's comment fixed does: open until the fix session says it is done; done on the head the review read and read
by the review since, it is pushed with the findings' fixes; done after the review's last read, it waits for that
read."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from handed import store  # noqa: E402


def flow(state_dir, repo_name, number, head=None, since=None):
    """{"open": the changes not done yet, "fixed": the ones done on `head` (the PR's head the review read at) and not
    pushed, "unread": of those, the ones done after `since` (the review's last read of your local work)}, each a list
    of ids."""
    found = {"open": [], "fixed": [], "unread": []}
    for change_id, change in store.of(state_dir, repo_name, number).items():
        done = change.get("done") or {}
        if not done:
            found["open"].append(change_id)
        elif not done.get("pushed") and done.get("head") == head:
            found["fixed"].append(change_id)
            if not since or str(done.get("at") or "") > since:
                found["unread"].append(change_id)
    return found


def unasked(state_dir, repo_name, number, head):
    """[(id, change)] done on `head` (the review's), not pushed, the review not asked to read it at that head."""
    return [(change_id, change) for change_id, change in store.of(state_dir, repo_name, number).items()
            if (change.get("done") or {}).get("head") == head and not change["done"].get("pushed")
            and change["done"].get("asked") != head]


def fixes(state_dir, repo_name, number):
    """{id: its few words for the push's message}: "handed by <session>: <what>"."""
    return {change_id: f"handed by {change.get('by')}: {change.get('what')}"
            for change_id, change in store.of(state_dir, repo_name, number).items() if change.get("done")}


def pushed(state_dir, repo_name, number, ids, sha):
    """The push `sha` the fix session was told to make carried these changes (other ids are left alone)."""
    for change_id in ids:
        if change_id.startswith(store.PREFIX):
            store.mark(state_dir, repo_name, number, change_id, pushed=sha)


def card(state_dir, repo_name, number):
    """The card's part: [{"id", "what", "why", "by", "at", "done": {"did", "at", "pushed"} or None}], in the order
    handed; where a fix is stays the review's."""
    return [{"id": change_id, "what": change.get("what"), "why": change.get("why") or "", "by": change.get("by"),
             "at": change.get("at"), "done": {field: change["done"][field] for field in ("did", "at", "pushed")
                                              if field in change["done"]} if change.get("done") else None}
            for change_id, change in store.of(state_dir, repo_name, number).items()]
