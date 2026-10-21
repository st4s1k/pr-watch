#!/usr/bin/python3
"""WORK.md's two numbered lists, for the runner's scripts: the Bugs (worked by the bug runner, tmux pr-watch-bugs)
and the Queue (the feature runner); and its "Waiting for the maintainer" list ("waiting", "- **title** ..." items).
The maintainer, 2026-10-06: "I want a separate queue for the bugs, given that we have a separate runner for them". An
item is a block: "N. **title** ..." and its following lines; a list ends at the next "## " header. The tools' work.md
has a Queue the same.

    lane_of(text)          "bugs" for an item tagged *(<size> · bug)*, else "queue" (its tag wherever it sits: a long
                           title puts it on the item's second line)
    read(text, lane)       (head, intro, items, tail); items are lists of lines
    readable(block)        an item's bold title, "" when it never closes
    without(intro, items, block)   the list with one item out, the lines glued under it kept
    write(head, intro, items, tail, lane)   the text with the list renumbered (a waiting list keeps its "- ")
    numbered(text, lane)   (the text with each item of that list written as a bullet numbered, their titles)
    ensure_bugs(text)      the text with an empty Bugs list before the Queue when it has none
    unbulleted(item_text)  an inbox item with the "- " before its bold title dropped, as a queue line begins
    unreadable(item_text)  why an inbox item cannot be queued (its bold title not first), or None
    unconfirmed(text)      a visible or behavioural item with no Confirmed: line (queue-add refuses it)
    insert(text, position, item_text) / remove(text, starts, exact)   the text with one item put in, or some
                           dropped; each raises NotApplied with why (queue-insert.py, queue-remove.py, inbox-apply.py,
                           ship.py: exact, the whole title)
    find(text, start, exact)   the text of the item remove(text, [start], exact) drops, "" when none (ship.py's look
                           check)

The order of a list is runner/groom.py's (the queue rule, Pinned items), for the runner and queue-add.py alike.
"""
import re

MARK = {"queue": "## Queue (in order)\n", "bugs": "## Bugs (in order)\n", "waiting": "## Waiting for the maintainer\n"}
DROPS = ("bugs", "queue", "waiting")                 # the lists remove() and find() look in
BUGS_INTRO = ("\nWorked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and "
              "the maintainer's bug\nreports. Order: size ascending; a new item goes after the ones of its size.\n")
ITEM = re.compile(r"\d+\. \*\*")
BULLET = re.compile(r"(?:- |\d+\. )\*\*")             # the waiting list's items: bullets, or numbered by hand (the board's
                                                     # reader/parked.ts takes both; two numbered ones held 15 inbox files, 2026-10-10)
LOOSE = re.compile(r"[-*] \*\*")                     # a Queue or Bugs item written as a bullet: "- **title** ..."
TAG = re.compile(r"\*\((S|M|L|XL) · (\w+)\)\*")
QUEUED = re.compile(r"^\s*Queued:\s*(\d{4}-\d{2}-\d{2} \d{2}:\d{2})", re.M)   # an item's "Queued: <local time>" line
BOLD = r"\*\*(.*?\S)\*\*"                         # a bold title: its closing ** never follows a space, as in Markdown
                                                     # (2026-10-15: the title 'begins with "- **" is queued' was cut at
                                                     # its own "- **", and the runner built it twice)


def lane_of(text):
    m = TAG.search(text)
    return "bugs" if m and m.group(2) == "bug" else "queue"


def ensure_bugs(text):
    if MARK["bugs"] in text:
        return text
    at = text.index(MARK["queue"])
    return text[:at] + MARK["bugs"] + BUGS_INTRO + "\n" + text[at:]


def bounds(text, lane):
    """Where the list <lane> begins (after its header) and ends (at the next "## " header) in <text>."""
    start = text.index(MARK[lane]) + len(MARK[lane])
    end = text.find("\n## ", start)
    return start, len(text) if end < 0 else end


def read(text, lane):
    start, end = bounds(text, lane)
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
        if lane == "waiting":                         # bullets; numbered ones kept in step
            out += [re.sub(r"^\d+\.", f"{n}.", block[0])] + block[1:]
            continue
        pad = " " * (len(str(n)) + 2)
        out += [re.sub(r"^\d+\.", f"{n}.", block[0])] + [re.sub(r"^ {3,4}", pad, line) if line.strip() else line
                                                          for line in block[1:]]
    body = "\n".join(intro + out)
    if items and not body.endswith("\n"):
        body += "\n"
    return head + body + tail


def numbered(text, lane):
    """(<text> with each item of the list <lane> written as a bullet ("- **title** ...", its next lines indented by 2)
    numbered like the others ("0. **title** ...", renumbered by write), the titles it numbered). On 2026-10-08 six tools
    items queued as bullets waited six hours: the tools runner read only numbered items and said its queue was empty.
    A bullet whose bold title never closes stays as it is (the tools runner names it in queue.log)."""
    if MARK[lane] not in text:
        return text, []
    start, end = bounds(text, lane)
    lines, loose, cur = text[start:end].split("\n"), [], None
    for i, line in enumerate(lines):
        if LOOSE.match(line):
            cur = [i]
            loose.append(cur)
        elif cur is not None and (line.startswith(" ") or not line.strip()):
            cur.append(i)                             # its next lines, indented, and the blank ones
        else:
            cur = None
    titles = []
    for at in loose:
        block = ["0. " + lines[at[0]][2:]] + [re.sub(r"^  (?=\S)", "   ", lines[i]) for i in at[1:]]
        if not readable(block):                       # its bold title never closes
            continue
        titles.append(title(block))
        for i, line in zip(at, block):
            lines[i] = line
    return text[:start] + "\n".join(lines) + text[end:], titles


def title(block):
    """An item's bold title, one that runs onto its next lines too (2026-10-07: "**A push of locally read work … read
    again.**" wrapped, and queue-insert.py died on it at the restart, its item never queued)."""
    return re.match(r"(?:\d+\.|-) " + BOLD, " ".join(line.strip() for line in block)).group(1)


def readable(block):
    """An item's bold title, or "" when it never closes (the runner cannot read that item)."""
    try:
        return title(block)
    except AttributeError:
        return ""


def outside(line):
    """True for a line not indented and not blank: in a list, where an item begins."""
    return bool(line.strip()) and not line.startswith((" ", "\t"))


def closing(items):
    """The blank lines that end the list, taken off its last item (to put back at its end after a change)."""
    trail = []
    while items and len(items[-1]) > 1 and not items[-1][-1].strip():
        trail.insert(0, items[-1].pop())
    return trail


def without(intro, items, block):
    """(intro, items) with <block> out of the list. The blank lines that end the list stay at its end. The lines glued
    under it that are not indented (another item, one the runner cannot read) stay in the list, under the item before:
    else that other item would leave with the one done."""
    trail = closing(items)
    cut = next((i for i, line in enumerate(block[1:], 1) if outside(line)), len(block))
    glued = block[cut:]
    del block[cut:]
    at = next(i for i, b in enumerate(items) if b is block)
    items = items[:at] + items[at + 1:]
    (items[at - 1] if at else intro).extend(glued)
    if items:
        items[-1] += trail
    elif glued:
        intro.extend(trail)
    return intro, items


def unbulleted(item_text):
    """<item_text> with the "- " before its bold title dropped: on 2026-10-15 11:07 four approved tools items were refused
    only because their first line began "- **", as a queue line does."""
    return re.sub(r"^(\s*)- (?=\*\*)", r"\1", item_text)


def block_of(item_text):
    """An inbox item's text as a block (numbered 0, lines after the first indented by 3)."""
    lines = unbulleted(item_text).rstrip("\n").split("\n")
    return ["0. " + lines[0]] + ["   " + line.strip() for line in lines[1:]]



def unconfirmed(text):
    """True for an item that changes what the maintainer sees or what runs by itself (not a bug, not a move-out) and
    carries no Confirmed: line (the maintainer, 2026-10-06: "yes" to queue-add refusing it, after four builds were
    stopped or redone in one evening on items queued before the look or behaviour was settled)."""
    m = TAG.search(text)
    if not m or m.group(2) == "bug" or unbulleted(text).lstrip().startswith("**Move-out:"):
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
    first = unbulleted(item_text).lstrip().split("\n", 1)[0]
    if re.match(r"\d+\. ", first):
        return "its first line starts with a number; begin it with its bold title (**...**): " + first[:60]
    if not first.startswith("**"):
        return "its first line does not begin with its bold title (**...**): " + first[:60]
    try:
        title(block_of(item_text.strip()))
    except AttributeError:
        return "its bold title has no closing **: " + first[:60]
    return None


def insert(text, position, item_text, lane=None):
    """The text with the item at <position> in its list (the Bugs for a bug, made when missing; else the Queue); <lane>
    names the list for every item (the tools' work.md has its Queue only)."""
    why = unreadable(item_text)
    if why:
        raise NotApplied(why)
    if lane is None:
        lane, text = lane_of(item_text), ensure_bugs(text)
    head, intro, items, tail = read(text, lane)
    block = block_of(item_text.strip())
    if any(title(block) in b[0] for b in items):
        raise NotApplied("already queued: " + title(block))
    items.insert(position - 1, block)
    return write(head, intro, items, tail), lane, items


def hits(block, start, exact=False):
    """True for an item whose bold title starts so, or is exactly that when exact."""
    return readable(block) == start if exact else readable(block).startswith(start)


def remove(text, starts, exact=False):
    """The text without the items whose bold title starts so (is exactly that when exact), from the Bugs, the Queue or
    Waiting for the maintainer; each start must match one item."""
    found = dict.fromkeys(starts, 0)
    for lane in DROPS:
        if MARK[lane] not in text:
            continue
        head, intro, items, tail = read(text, lane)
        for s in starts:
            found[s] += sum(1 for b in items if hits(b, s, exact))
        keep = [b for b in items if not any(hits(b, s, exact) for s in starts)]
        text = write(head, intro, keep, tail, lane)
    many = "items have that title" if exact else "items start so"
    off = [f"not found: {s}" if n == 0 else f"{n} {many}: {s}" for s, n in found.items() if n != 1]
    if off:
        raise NotApplied("; ".join(off))
    return text


def find(text, start, exact=False):
    """The item whose bold title starts so (is exactly that when exact), from the Bugs, the Queue or Waiting for the
    maintainer, its lines as one text; "" when none is there."""
    for lane in DROPS:
        if MARK[lane] in text:
            block = next((b for b in read(text, lane)[2] if hits(b, start, exact)), None)
            if block:
                return "\n".join(block)
    return ""
