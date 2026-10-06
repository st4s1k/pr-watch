#!/usr/bin/python3
"""WORK.md's two numbered lists, for the runner's scripts: the Bugs (worked by the bug runner, tmux pr-watch-bugs)
and the Queue (the feature runner); and its "Waiting for the maintainer" list ("waiting", "- **title** ..." items).
The maintainer, 2026-10-06: "I want a separate queue for the bugs, given that we have a separate runner for them". An
item is a block: "N. **title** ..." and its following lines; a list ends at the next "## " header. The tools' work.md
has a Queue the same.

    lane_of(text)          "bugs" for an item tagged *(<size> · bug)*, else "queue" (its tag wherever it sits: a long
                           title puts it on the item's second line)
    read(text, lane)       (head, intro, items, tail); items are lists of lines
    write(head, intro, items, tail, lane)   the text with the list renumbered (a waiting list keeps its "- ")
    ensure_bugs(text)      the text with an empty Bugs list before the Queue when it has none

The order of a list is runner/groom.py's (the queue rule, Pinned items), for the runner and queue-add.py alike.
"""
import re

MARK = {"queue": "## Queue (in order)\n", "bugs": "## Bugs (in order)\n", "waiting": "## Waiting for the maintainer\n"}
BUGS_INTRO = ("\nWorked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and "
              "the maintainer's bug\nreports. Order: size ascending; a new item goes after the ones of its size.\n")
ITEM = re.compile(r"\d+\. \*\*")
BULLET = re.compile(r"- \*\*")                       # the waiting list's items
TAG = re.compile(r"\*\((S|M|L|XL) · (\w+)\)\*")


def lane_of(text):
    m = TAG.search(text)
    return "bugs" if m and m.group(2) == "bug" else "queue"


def ensure_bugs(text):
    if MARK["bugs"] in text:
        return text
    at = text.index(MARK["queue"])
    return text[:at] + MARK["bugs"] + BUGS_INTRO + "\n" + text[at:]


def read(text, lane):
    start = text.index(MARK[lane]) + len(MARK[lane])
    end = text.find("\n## ", start)
    end = len(text) if end < 0 else end
    head, body, tail = text[:start], text[start:end], text[end:]
    intro, items, cur = [], [], None
    starts = BULLET if lane == "waiting" else ITEM
    for line in body.split("\n"):
        if starts.match(line):
            cur = [line]
            items.append(cur)
        elif cur is not None:
            cur.append(line)
        else:
            intro.append(line)
    return head, intro, items, tail


def write(head, intro, items, tail, lane=None):
    out = []
    for n, block in enumerate(items, 1):
        if lane == "waiting":                         # bullets: no number to keep in step
            out += block
            continue
        pad = " " * (len(str(n)) + 2)
        out += [re.sub(r"^\d+\.", f"{n}.", block[0])] + [re.sub(r"^ {3,4}", pad, line) if line.strip() else line
                                                          for line in block[1:]]
    body = "\n".join(intro + out)
    if items and not body.endswith("\n"):
        body += "\n"
    return head + body + tail


def title(block):
    """An item's bold title, one that runs onto its next lines too (2026-10-07: "**A push of locally read work … read
    again.**" wrapped, and queue-insert.py died on it at the restart, its item never queued)."""
    return re.match(r"(?:\d+\.|-) \*\*(.+?)\*\*", " ".join(line.strip() for line in block)).group(1)


def block_of(item_text):
    """An inbox item's text as a block (numbered 0, lines after the first indented by 3)."""
    lines = item_text.rstrip("\n").split("\n")
    return ["0. " + lines[0]] + ["   " + line.strip() for line in lines[1:]]

