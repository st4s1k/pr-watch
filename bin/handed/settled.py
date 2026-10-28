"""Where each handed change stands, for Auto-push (bin/pushready.py) and the push seen (bin/pushseen.py), as a
teammate's comment fixed does: open until the fix session says it is done; done on the head the review read and read
by the review since, it is pushed with the findings' fixes; done after the review's last read, it waits for that
read."""
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from handed import store  # noqa: E402

MOVE = re.compile(r"\bonto ([0-9a-f]{7,40})\b")        # a hand to move the branch onto a head: its first sha


def flow(state_dir, repo_name, number, head=None, since=None):
    """{"open": the changes not done yet, "fixed": the ones done on `head` (the PR's head the review read at) and not
    pushed, "unread": of those, the ones done after `since` (the review's last read of your local work) and not read: a
    change done with no new code counts as read}, each a list
    of ids."""
    found = {"open": [], "fixed": [], "unread": []}
    for change_id, change in store.of(state_dir, repo_name, number).items():
        done = change.get("done") or {}
        if change.get("closed"):
            continue
        if not done:
            found["open"].append(change_id)
        elif not done.get("pushed") and done.get("head") == head:
            found["fixed"].append(change_id)
            if not done.get("read") and (not since or str(done.get("at") or "") > since):
                found["unread"].append(change_id)
    return found


def unasked(state_dir, repo_name, number, head):
    """[(id, change)] done on `head` (the review's), not pushed, the review not asked to read it at that head."""
    return [(change_id, change) for change_id, change in store.of(state_dir, repo_name, number).items()
            if not change.get("closed") and (change.get("done") or {}).get("head") == head
            and not change["done"].get("pushed") and not change["done"].get("read")
            and change["done"].get("asked") != head]


def fixes(state_dir, repo_name, number):
    """{id: its few words for the push's message}: "handed by <session>: <what>"."""
    return {change_id: f"handed by {change.get('by')}: {change.get('what')}"
            for change_id, change in store.of(state_dir, repo_name, number).items() if change.get("done")}


def pushed(state_dir, repo_name, number, ids, sha, at=None):
    """The push `sha` (made at `at`) the fix session was told to make carried these changes (other ids are left alone)."""
    for change_id in ids:
        if change_id.startswith(store.PREFIX):
            store.mark(state_dir, repo_name, number, change_id, pushed=sha, pushed_at=at)


def moved_onto(what):
    """The sha a hand says to move the branch onto, or None when it is not a move."""
    found = MOVE.search(what or "")
    return found.group(1) if found else None


def replace_moves(state_dir, repo_name, number, new_id):
    """A new move hand closes the open move hands before it: "replaced by <new_id>"."""
    changes = store.of(state_dir, repo_name, number)
    older = [one for one, change in changes.items()
             if one != new_id and moved_onto(change.get("what")) and not change.get("done")]
    store.close(state_dir, repo_name, number, older, f"replaced by {new_id}")


def closed_by_head(change, head):
    """Why a still open move hand is closed: the PR's head `head` is the one it names, else its stored reason."""
    sha = moved_onto(change.get("what"))
    if not change.get("done") and sha and head and str(head).startswith(sha):
        return f"done in {sha}"
    return change.get("closed") or None


def card(state_dir, repo_name, number, head=None):
    """The card's part: [{"id", "what", "why", "by", "finding" (the finding it rides with, "" for none), "at", "done":
    {"did", "at", "pushed"} or None, "closed": why or None}], in the order handed; where a fix is stays the review's.
    `head`: the PR's head now; a move hand naming it is closed (a push carried it)."""
    return [{"id": change_id, "closed": closed_by_head(change, head), "what": change.get("what"),
             "why": change.get("why") or "", "by": change.get("by"), "finding": change.get("finding") or "",
             "at": change.get("at"),
             "done": {field: change["done"][field] for field in ("did", "at", "pushed") if field in change["done"]}
             if change.get("done") else None}
            for change_id, change in store.of(state_dir, repo_name, number).items()]
