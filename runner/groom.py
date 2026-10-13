#!/usr/bin/python3
"""groom.py: the queues kept in order by themselves (the maintainer, 2026-10-07: "you can even groom the queue"), and
the one place that says what that order is: the runner sorts with it, queue-add.py places a new item with it.

The order: an item Pinned first (its "Pinned: first …" line) at the top, in the order they came; one Pinned (right)
after "<title>" right after the item of that title (where it is, when that item is not in the list); another Pinned
item, and one with no *(size · kind)* tag, where it is; the rest by the queue rule (DECISIONS): size ascending (S, M, L,
XL), then kind (bug, behaviour, feature, docs, polish), move-outs before every visible item (the maintainer,
2026-10-13: "finish with the plugin architecture, the moveouts, and then features"; move-outs last from 2026-10-06), the tests job's "<test> fails on vX.Y.Z." bugs after every other
bug (the maintainer, 2026-10-09: "move test bugs to the bottom plz"); equal ones keep the order they came in, so a new
item goes after the ones of its own size and kind.

  groom.py sort <file> <list>...            sorts those lists of <file> in place: PR Watch's WORK.md (queue, bugs) at
                                            every apply of a runner's inbox, the tools' work.md (queue) too. An item
                                            written as a bullet ("- **title** ...") is numbered first. Prints each
                                            move, "<from> → <to> <title>", and each item numbered, "numbered (it was a
                                            bullet): <title>"
  groom.py begin                            the daily groom session starts: state/groom.json afresh
  groom.py drop <list> <title start> <why>  that session drops an item it proved shipped or duplicated: queue, bugs
                                            and waiting (PR Watch's WORK.md) through the runners' inboxes, a
                                            remove-groom-*.txt the runner applies at its next look (a name taken
                                            gets a number); tools straight from work.md (the runner commits it)
  groom.py ask <list> <title start> <why>   one it could not prove: a question for the maintainer, on the dev board
  groom.py summary                          what that session did, in one line for queue.log

state/groom.json: {"at": ISO, "dropped": [{list, title, why}], "asks": [{list, title, why}]}."""
import datetime
import glob
import json
import os
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402
import queuefile  # noqa: E402

RECORD = paths.state("groom.json")
WORK_MD = os.path.join(paths.ROOT, "work.md")
REPO = os.path.expanduser("~/Workspace/pr-watch")
LISTS = ("queue", "bugs", "waiting", "tools")
SIZES, KINDS = ["S", "M", "L", "XL"], ["bug", "behaviour", "feature", "docs", "polish"]
FAILED_TEST = re.compile(r"\*\*\S+ fails on v\d")      # a tests job bug item (runner/ts/bugitems.ts)
PIN = re.compile(r"Pinned:\s*(\w*)")
AFTER = re.compile(r'Pinned:\s*(?:right\s+)?after\s+["“]([^"”]+)["”]', re.I)
INBOX = {"queue": os.path.join(paths.ROOT, "inbox"), "waiting": os.path.join(paths.ROOT, "inbox"),
         "bugs": os.path.join(paths.ROOT, "inbox", "bugs")}


def rank(text):
    """(not a move-out, a failed test, size, kind) of an item's text (its number or not), smaller first; None when it has no
    tag, or a kind the rule does not know."""
    m = queuefile.TAG.search(text)
    if not m or m.group(2) not in KINDS:
        return None
    head = re.sub(r"^\d+\. ", "", text.lstrip())
    return (not head.startswith("**Move-out:"), bool(FAILED_TEST.match(head)), SIZES.index(m.group(1)),
            KINDS.index(m.group(2)))


def pin(block):
    """("first", None) for an item Pinned first, ("after", <title>) for one Pinned (right) after "<title>", ("here",
    None) for one Pinned anywhere else, (None, None) for one not pinned."""
    text = "\n".join(block)
    m, after = PIN.search(text), AFTER.search(text)
    if not m:
        return None, None
    return ("first", None) if m.group(1).lower() == "first" else ("after", after.group(1)) if after else ("here", None)


def bold(block):
    """An item's bold title, numbered, bulleted or neither."""
    m = re.search(r"\*\*(.+?)\*\*", block[0] if block else "")
    return m.group(1) if m else ""


def order(blocks):
    """The indexes of <blocks> (each an item's lines) in the list's order."""
    pins = [pin(b) for b in blocks]
    anchor = {}                                       # an item Pinned after another: that one's index, when it is here
    for i, (kind, title) in enumerate(pins):
        if kind == "after":
            anchor[i] = next((j for j, b in enumerate(blocks) if j != i and bold(b).rstrip(".").startswith(title.rstrip("."))), None)
    follows = [i for i, j in anchor.items() if j is not None]
    first = [i for i, (kind, _) in enumerate(pins) if kind == "first"]
    rest = [i for i in range(len(blocks)) if i not in first and i not in follows]
    fixed = [pins[i][0] in ("here", "after") or rank("\n".join(blocks[i])) is None for i in rest]
    ranked = iter(sorted([i for i, f in zip(rest, fixed) if not f], key=lambda i: rank("\n".join(blocks[i]))))
    out = first + [i if f else next(ranked) for i, f in zip(rest, fixed)]
    waiting = list(follows)
    while waiting:                                    # each right after its item (and after the ones put there before it)
        placed = [i for i in waiting if anchor[i] in out]
        if not placed:                                # pinned after one another in a ring: where they are
            out += waiting
            break
        for i in placed:
            at = out.index(anchor[i]) + 1
            while at < len(out) and anchor.get(out[at]) == anchor[i]:
                at += 1
            out.insert(at, i)
            waiting.remove(i)
    return out


def place(items, text):
    """(where a new item goes, 1 for the top; the list's items in order, without it): <items> the list's texts,
    <text> the new item's."""
    new = order([i.split("\n") for i in items] + [text.split("\n")])
    return new.index(len(items)) + 1, [items[i] for i in new if i < len(items)]


def groomed(items):
    """(the blocks in the list's order, [(title, from, to)] of those that moved): the fewest items that, taken out and
    put back, make the new order; the others keep theirs, relative to each other."""
    new = order(items)
    runs = []                                         # runs[k]: the longest kept order ending at new[k]
    for k, i in enumerate(new):
        before = [r for r in runs if r[-1] < i]
        runs.append(max(before, key=len) + [i] if before else [i])
    kept = set(max(reversed(runs), key=len)) if runs else set()   # of equal ones: the later items stay
    name = lambda b: queuefile.readable(b) or b[0].strip()   # one whose title never closes: its first line
    return [items[i] for i in new], [(name(items[i]), i + 1, k + 1) for k, i in enumerate(new)
                                     if i not in kept and i != k]


def sort(path, lanes):
    """Each list numbered and in the rule's order; what it did, a line each: each item numbered, each move."""
    text, said = open(path).read(), []
    for lane in lanes:
        if queuefile.MARK[lane] not in text:
            continue
        text, loose = queuefile.numbered(text, lane)
        said += [f"numbered (it was a bullet): {t}" for t in loose]
        head, intro, items, tail = queuefile.read(text, lane)
        trail = queuefile.closing(items)                # the blank lines that end the list stay at its end
        items, moves = groomed(items)
        if items:
            items[-1] += trail
        text = queuefile.write(head, intro, items, tail, lane)
        said += [f"{a} → {b} {t}" for t, a, b in moves]
    if said:                                            # nothing said: the file as it was (the runner commits what
                                                        # it says)
        open(path, "w").write(text)
    return said


def load():
    try:
        with open(RECORD) as f:
            return json.load(f)
    except (OSError, ValueError):
        return {"at": "", "dropped": [], "asks": []}


def save(record):
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(RECORD), prefix=".groom.", suffix=".tmp")
    with os.fdopen(fd, "w") as f:
        json.dump(record, f, indent=1)
    os.replace(tmp, RECORD)


def text_of(lane):
    """Where <lane> is: the tools' work.md, else PR Watch's WORK.md on origin/main."""
    if lane == "tools":
        return open(WORK_MD).read()
    return subprocess.run(["git", "-C", REPO, "show", "origin/main:WORK.md"], capture_output=True, text=True).stdout


def find(lane, start):
    """The full title of the item of <lane> whose title starts so; None when none does."""
    text, at = text_of(lane), "queue" if lane == "tools" else lane
    if queuefile.MARK[at] not in text:
        return None
    titles = map(queuefile.readable, queuefile.read(text, at)[2])
    return next((t for t in titles if t and t.startswith(start.rstrip("."))), None)


def edited(path):
    """True while <path> has changes its git does not have (someone edits it): the groom leaves it alone."""
    folder, name = os.path.split(path)
    return subprocess.run(["git", "-C", folder, "diff", "--quiet", "HEAD", "--", name], capture_output=True).returncode != 0


def drop(lane, start, why):
    title = find(lane, start)
    if not title:
        sys.exit(f"groom.py drop: no item of {lane} starts with {start!r}")
    if lane == "tools" and edited(WORK_MD):             # someone edits work.md now: asked instead
        note("asks", lane, title, why + " (work.md was being edited: not dropped)")
        print(f"asked, not dropped (work.md is being edited): {title}")
        return
    if lane == "tools":                                 # the tools' queue: straight from work.md
        text = open(WORK_MD).read()
        head, intro, items, tail = queuefile.read(text, "queue")
        found = next(b for b in items if queuefile.readable(b) == title)
        intro, items = queuefile.without(intro, items, found)
        open(WORK_MD, "w").write(queuefile.write(head, intro, items, tail, "queue"))
    else:                                               # PR Watch's: the runner applies it at its next look
        removal(INBOX[lane], title)
    note("dropped", lane, title, why)
    print(f"dropped from {lane}: {title}")


def removal(folder, title):
    """Writes remove-groom-<the title's first 40 letters>.txt in <folder>, its line the title. A name already taken
    gets a number (-2, -3 …): a drop never writes over a removal still waiting (2026-10-08: two Bugs titles alike for
    40 letters, the second drop wrote over the first). The same title already waiting: that file is kept, no other."""
    os.makedirs(folder, exist_ok=True)
    slug, line = re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")[:40].rstrip("-"), title.rstrip(".") + "\n"
    for path in glob.glob(os.path.join(folder, f"remove-groom-{slug}*.txt")):   # the same title waits, any number: kept
        if open(path).read() == line:
            return path
    n = 1
    while True:
        path = os.path.join(folder, f"remove-groom-{slug}{'' if n == 1 else f'-{n}'}.txt")
        try:
            with open(path, "x") as f:                  # "x": never over a file already there
                f.write(line)
            return path
        except FileExistsError:
            n += 1


def note(kind, lane, title, why):
    record = load()
    record.setdefault(kind, []).append({"list": lane, "title": title.rstrip("."), "why": why})
    save(record)


def summary():
    r = load()
    said = lambda xs: "; ".join(f"{x['title']} ({x['list']}: {x['why']})" for x in xs)
    return (f"{len(r['dropped'])} dropped" + (f": {said(r['dropped'])}" if r["dropped"] else "")
            + f" · {len(r['asks'])} asked" + (f": {said(r['asks'])}" if r["asks"] else ""))


def main(args):
    if args[:1] == ["sort"] and len(args) >= 3 and all(a in ("queue", "bugs") for a in args[2:]):
        for line in sort(args[1], args[2:]):
            print(line)
    elif args == ["begin"]:
        save({"at": datetime.datetime.now().isoformat(timespec="seconds"), "dropped": [], "asks": []})
    elif args[:1] == ["drop"] and len(args) == 4 and args[1] in LISTS:
        drop(*args[1:])
    elif args[:1] == ["ask"] and len(args) == 4 and args[1] in LISTS:
        note("asks", args[1], find(args[1], args[2]) or args[2], args[3])
    elif args == ["summary"]:
        print(summary())
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
