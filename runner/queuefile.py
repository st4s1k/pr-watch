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
    unreadable(item_text)  why an inbox item cannot be queued (its bold title not first), or None
    unconfirmed(text)      a visible or behavioural item with no Confirmed: line (queue-add refuses it)
    insert(text, position, item_text) / remove(text, starts)   the text with one item put in, or some dropped;
                           each raises NotApplied with why (queue-insert.py, queue-remove.py, inbox-apply.py)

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



def unconfirmed(text):
    """True for an item that changes what the maintainer sees or what runs by itself (not a bug, not a move-out) and
    carries no Confirmed: line (the maintainer, 2026-10-06: "yes" to queue-add refusing it, after four builds were
    stopped or redone in one evening on items queued before the look or behaviour was settled)."""
    m = TAG.search(text)
    if not m or m.group(2) == "bug" or text.lstrip().startswith("**Move-out:"):
        return False
    return "Confirmed:" not in text


def unconfirmed_warning(text):
    """The line queue-insert.py and the runner's apply leave in queue.log for an unconfirmed item, or ""."""
    return ("warning: queued without a Confirmed: line (the maintainer's yes to its look or behaviour): "
            + text.split("\n", 1)[0][:90] + "\n") if unconfirmed(text) else ""


class NotApplied(Exception):
    """Why an inbox item or removal cannot be applied, in plain words."""


def unreadable(item_text):
    """Why an inbox item cannot be queued, or None: it must begin with its bold title, no number (2026-10-07: two
    items whose first line began "1. **" passed queue-add.py and failed at the runner's apply)."""
    first = item_text.lstrip().split("\n", 1)[0]
    if re.match(r"\d+\. ", first):
        return "its first line starts with a number; begin it with its bold title (**...**): " + first[:60]
    if not first.startswith("**"):
        return "its first line does not begin with its bold title (**...**): " + first[:60]
    try:
        title(block_of(item_text.strip()))
    except AttributeError:
        return "its bold title has no closing **: " + first[:60]
    return None


def insert(text, position, item_text):
    """The text with the item at <position> in its list (the Bugs for a bug, made when missing; else the Queue)."""
    why = unreadable(item_text)
    if why:
        raise NotApplied(why)
    lane = lane_of(item_text)
    head, intro, items, tail = read(ensure_bugs(text), lane)
    block = block_of(item_text.strip())
    if any(title(block) in b[0] for b in items):
        raise NotApplied("already queued: " + title(block))
    items.insert(position - 1, block)
    return write(head, intro, items, tail), lane, items


def remove(text, starts):
    """The text without the items whose bold title starts so, from the Bugs, the Queue or Waiting for the maintainer;
    each start must match one item."""
    found = dict.fromkeys(starts, 0)
    for lane in ("bugs", "queue", "waiting"):
        if MARK[lane] not in text:
            continue
        head, intro, items, tail = read(text, lane)
        for s in starts:
            found[s] += sum(1 for b in items if title(b).startswith(s))
        keep = [b for b in items if not any(title(b).startswith(s) for s in starts)]
        text = write(head, intro, keep, tail, lane)
    off = [f"not found: {s}" if n == 0 else f"{n} items start so: {s}" for s, n in found.items() if n != 1]
    if off:
        raise NotApplied("; ".join(off))
    return text
