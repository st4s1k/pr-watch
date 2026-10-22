#!/usr/bin/python3
"""The tickets' folders and their labels, read with no Claude session and no Jira. The jira-ticket skill keeps a WORK.md
in each ticket's folder (<service>/<EPIC>/<ROOT>/WORK.md, the folder named after its key; an epic's folder has none);
its title "# ABC-120 — UPL-018: Retry the upload" labels the folder's story "UPL-018": the first key-shaped name in it
of another project than the folder's key (one of the same project is another ticket the title names). The story is
the one the folder's key is part of (ticketroot.index()). A session named "UPL-018" or "ABC-120" is that story's
(bin/ticketsession.py), and the session Auto-fix starts is named with the label (bin/devstart.py).

Why: the maintainer (2026-10-07), when a PR of the story labelled UPL-018 told the session named for another story's
label, the first one on its branch: "isn't this <label>?", then "ok" to never choosing a session named for another
story.
"""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from cards.api import ticketkey  # noqa: E402
from tickets import ticketroot  # noqa: E402

WORK = "WORK.md"                                       # in a ticket's folder, its first line the title
walked = {}                                            # {folder: (when, folders())}


def title(folder):
    """The first line of the folder's WORK.md, or ""."""
    try:
        with open(os.path.join(folder, WORK), encoding="utf-8", errors="replace") as source:
            return source.readline()
    except OSError:
        return ""


def label_in(key, line):
    """The label a ticket folder's title gives its key: its first key-shaped name of another project, or None."""
    project = key.split("-")[0]
    return next((one for one in ticketkey.keys("title", line) if one.split("-")[0] != project), None)


def folders(base):
    """{"tickets": {key: its story}, "labels": {label: its story}} of every ticket folder in the tickets folder
    `base`: a folder named after a key, with a WORK.md."""
    stories, found = ticketroot.index(base), {"tickets": {}, "labels": {}}
    for at, names in ticketroot.tree(base):
        key = os.path.basename(at)
        if WORK not in names or not ticketkey.KEY.fullmatch(key):
            continue
        story = found["tickets"].setdefault(key, stories.get(key, key))
        label = label_in(key, title(at))
        if label:
            found["labels"].setdefault(label, story)
    return found


def index(folder):
    """folders() of the tickets folder, kept_walk()'s (bin/tickets/ticketroot.py)."""
    return ticketroot.kept_walk(walked, folder, folders)


def story_of(config, name):
    """The story a ticket folder's label or key names, or None."""
    found = index(config.get("tickets_dir"))
    return found["labels"].get(name) or found["tickets"].get(name)


def of(config, story):
    """A story's labels, sorted: the first names the session Auto-fix starts."""
    return sorted(label for label, one in index(config.get("tickets_dir"))["labels"].items() if story and one == story)
