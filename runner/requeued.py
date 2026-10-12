"""requeued.py: what an item the bug runner dropped was queued again as (the maintainer, 2026-10-13: "says bugs queued
but I can't find them in the bug queue"): each removal in its inbox (inbox/bugs, and done/ once the change is on main:
the log line comes first), its first line the title start it dropped, and the titles of the items that may have come
with it: the same name first (NN-<name>.item), then those written in the same moment (inbox-apply.py's 10 min).
errorstore.py's follow() takes the one named in the same "WORK.md: queued" line. The groom's removals (remove-groom-*)
come with no item. The same in devboard/hooks/reader/requeued.ts (a change to one goes to the other)."""
import os
import re

import paths

INBOX = os.path.join(paths.ROOT, "inbox", "bugs")
MOMENT = 600                                               # s, inbox-apply.py's: written this close, the same moment


def own(name):
    """02-tmux-long.item: tmux-long."""
    return re.sub(r"\.item$", "", re.sub(r"^\d+-", "", name))


def first_line(path):
    try:
        with open(path) as f:
            return (f.read().splitlines() or [""])[0].strip()
    except OSError:
        return ""


def title_of(path):
    """An inbox item's title: the first bold words of its file (reader/asks.ts inboxTitle)."""
    try:
        with open(path) as f:
            m = re.search(r"\*\*(.+?)\*\*", f.read())
    except OSError:
        return ""
    return re.sub(r"\.+$", "", m.group(1)) if m else ""


def files_of(inbox):
    """[(path, name, mtime)]: the files of <inbox> and its done/, each folder in name order."""
    found = []
    for folder in (inbox, os.path.join(inbox, "done")):
        try:
            names = sorted(n for n in os.listdir(folder) if not n.startswith(".") and os.path.isfile(os.path.join(folder, n)))
        except OSError:
            continue
        found += [(os.path.join(folder, n), n, os.path.getmtime(os.path.join(folder, n))) for n in names]
    return found


def requeues(inbox=None):
    """[{start, titles}]: each removal in <inbox> (INBOX) with the titles of its items, nearest first."""
    files = files_of(inbox or INBOX)
    items = [f for f in files if f[1].endswith(".item")]
    found = []
    for path, name, at in files:
        if not re.fullmatch(r"remove-.+\.txt", name) or name.startswith("remove-groom-"):
            continue
        start = first_line(path)
        if not start:
            continue
        named = [f for f in items if own(f[1]) == name[7:-4]]
        near = sorted((f for f in items if f not in named and abs(f[2] - at) <= MOMENT), key=lambda f: abs(f[2] - at))
        titles = [title_of(f[0]) for f in named + near]
        found.append({"start": start, "titles": [t for t in titles if t]})
    return found
