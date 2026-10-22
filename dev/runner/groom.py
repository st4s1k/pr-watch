#!/usr/bin/python3
"""groom.py: the queues kept in order by themselves (the maintainer, 2026-10-07: "you can even groom the queue"), and
the one place that says what that order is: the runner sorts with it, queue-add.py places a new item with it.

The order: an item Pinned first (its "Pinned: first …" line) at the top, in the order they came; one Pinned (right)
after "<title>" right after the item of that title (where it is, when that item is not in the list); another Pinned
item, and one with no *(size · kind)* tag, where it is; the rest by turns over size (the maintainer, 2026-10-21: "I
want a weighted round robin on the queues, to avoid item starvation"): S S S M M L, round and round, from the turn
saved in state/queue-turns.json; a size with no item passes its turn to the next (S, M, L, S); XL takes L's turn. In a
size: bug, behaviour, feature, docs, polish, then the oldest Queued first, the move-outs last. An item whose
"Queued: YYYY-MM-DD HH:MM" line is over 3 days old goes right after the pinned ones, oldest first, whatever its size
(inbox-apply.py writes that line when an item comes in; a fold of items keeps the oldest part's; one in PR Watch's
WORK.md with none gets it from git at the sort: runner/gitstamp.py).

  groom.py sort <file> <list>...            sorts those lists of <file> in place: PR Watch's WORK.md (queue, bugs) at
                                            every apply of a runner's inbox, the tools' work.md (queue) too. An item
                                            written as a bullet ("- **title** ...") is numbered first. Prints each
                                            move, "<from> → <to> <title>", and each item numbered, "numbered (it was a
                                            bullet): <title>"; each WORK.md item given its Queued line from git,
                                            "stamped from git: <title>"; a line "turn <S|M|L>" (the next turn) for
                                            each list that moved, and "waited 3 days: <title> goes next" once for
                                            each item that crossed 3 days
  groom.py turn <file|folder> <queue|bugs> <title>   a runner started that item: its list's turn moves on past it (not
                                            for a pinned or 3-day item); a folder (dev/queue/tools): its .item files
                                            are the list, its name the turn's key
  groom.py begin <queues|tools>             a groom session starts (after an item is added): that scope's part of
                                            state/groom.json afresh, the other scope's kept. queues: queue, bugs and
                                            waiting; tools: tools
  groom.py drop <list> <title start> <why>  that session drops an item it proved shipped or duplicated: queue, bugs
                                            and waiting (PR Watch's WORK.md) through the runners' inboxes, a
                                            remove-groom-*.txt the runner applies at its next look (a name taken
                                            gets a number); tools: its file in dev/queue/tools/ deleted and the
                                            deletion committed on the `queue` branch
  groom.py ask <list> <title start> <why>   one it could not prove: a question for the maintainer, on the dev board
  groom.py summary <queues|tools>           what that scope's session did, in one line for queue.log

state/groom.json: {"at": ISO, "dropped": [{list, title, why}], "asks": [{list, title, why}]}.
state/queue-turns.json: {"queue": 0, "bugs": 0, "testfix": 0, "tools": 0, "said": ["<file>: <title>"]}: each list's next slot of the
six (S S S M M L), and the 3-day items already said."""
import copy
import datetime
import glob
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gitstamp  # noqa: E402
import paths  # noqa: E402
import queuedir  # noqa: E402
import queuefile  # noqa: E402
import records  # noqa: E402

RECORD = paths.state("groom.json")
REPO = paths.REPO
LISTS = ("queue", "bugs", "waiting", "tools")
SCOPES = {"queues": ("queue", "bugs", "waiting"), "tools": ("tools",)}   # the lists one groom session looks at
SIZES, KINDS = ["S", "M", "L", "XL"], ["bug", "behaviour", "feature", "docs", "polish"]
CYCLE, NEXT = "SSSMML", {"S": "M", "M": "L", "L": "S"}   # the turns over size; a size with no item passes its turn on
TURNS = paths.state("queue-turns.json")
EMPTY_TURNS = {"queue": 0, "bugs": 0, "testfix": 0, "tools": 0, "said": []}
STAMP = queuefile.QUEUED                                # an item's "Queued: YYYY-MM-DD HH:MM" line
JUMP = datetime.timedelta(hours=72)                     # an item queued longer ago goes next (the maintainer, 2026-10-21)
PIN = re.compile(r"Pinned:\s*(\w*)")
AFTER = re.compile(r'Pinned:\s*(?:right\s+)?after\s+["“]([^"”]+)["”]', re.I)
INBOX = {"queue": os.path.join(paths.ROOT, "inbox"), "waiting": os.path.join(paths.ROOT, "inbox"),
         "bugs": os.path.join(paths.ROOT, "inbox", "bugs"), "testfix": os.path.join(paths.ROOT, "inbox", "tests")}


def rank(text):
    """(a move-out, kind) of an item's text (its number or not): the order inside a size, smaller first; None when it
    has no tag, or a kind the rule does not know."""
    m = queuefile.TAG.search(text)
    if not m or m.group(2) not in KINDS:
        return None
    head = re.sub(r"^\d+\. ", "", text.lstrip())
    return head.startswith("**Move-out:"), KINDS.index(m.group(2))


def bucket(text):
    """The size whose turn an item takes: S, M or L (XL takes L's)."""
    size = queuefile.TAG.search(text).group(1)
    return "L" if size == "XL" else size


def queued(text):
    """When an item was queued (local time), from its "Queued:" line; None when it has none, or not a date."""
    m = STAMP.search(text)
    try:
        return datetime.datetime.strptime(m.group(1), "%Y-%m-%d %H:%M") if m else None
    except ValueError:
        return None


def overdue(text, now):
    """True for an item queued more than JUMP before <now>."""
    at = queued(text)
    return bool(at and at < now - JUMP)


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
    m = re.search(queuefile.BOLD, block[0] if block else "")
    return m.group(1) if m else ""


def plain(blocks):
    """The indexes of the blocks the turns place: not pinned, and with a size and kind the rule knows."""
    return [i for i, b in enumerate(blocks) if pin(b)[0] is None and rank("\n".join(b)) is not None]


def laid(blocks, idx, turn, now):
    """(the 3-day items, the others): <idx> the indexes the turns place. The 3-day ones, oldest first; the others by the
    turns from slot <turn>: each size's items in its order (rank, then oldest), the slot's size next, an empty size
    passing its turn to the next."""
    text = lambda i: "\n".join(blocks[i])
    jumped = sorted((i for i in idx if overdue(text(i), now)), key=lambda i: (queued(text(i)), i))
    sizes = {s: sorted((i for i in idx if i not in jumped and bucket(text(i)) == s),
                       key=lambda i: (rank(text(i)), queued(text(i)) or datetime.datetime.min, i)) for s in "SML"}
    turned, slot = [], turn                           # an item with no stamp is older than any with one
    while any(sizes.values()):
        size = CYCLE[slot % len(CYCLE)]
        while not sizes[size]:
            size = NEXT[size]
        turned.append(sizes[size].pop(0))
        slot += 1
    return jumped, turned


def order(blocks, turn=0, now=None):
    """The indexes of <blocks> (each an item's lines) in the list's order; <turn>: the list's slot of the six (CYCLE),
    <now> for the 3-day jump."""
    pins = [pin(b) for b in blocks]
    anchor = {}                                       # an item Pinned after another: that one's index, when it is here
    for i, (kind, title) in enumerate(pins):
        if kind == "after":
            anchor[i] = next((j for j, b in enumerate(blocks) if j != i and bold(b).rstrip(".").startswith(title.rstrip("."))), None)
    follows = [i for i, j in anchor.items() if j is not None]
    first = [i for i, (kind, _) in enumerate(pins) if kind == "first"]
    rest = [i for i in range(len(blocks)) if i not in first and i not in follows]
    free = plain(blocks)
    jumped, turned = laid(blocks, free, turn, now or datetime.datetime.now())
    ranked = iter(jumped + turned)
    out = first + [next(ranked) if i in free else i for i in rest]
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


def place(items, text, turn=0, now=None):
    """(where a new item goes, 1 for the top; the list's items in order, without it): <items> the list's texts,
    <text> the new item's, <turn> the list's slot (turns())."""
    now = now or datetime.datetime.now()
    if not queued(text):                              # new: the newest of its size and kind, as inbox-apply.py stamps it
        text += f"\nQueued: {now:%Y-%m-%d %H:%M}"
    new = order([i.split("\n") for i in items] + [text.split("\n")], turn, now)
    return new.index(len(items)) + 1, [items[i] for i in new if i < len(items)]


def groomed(items, turn=0, now=None):
    """(the blocks in the list's order, [(title, from, to)] of those that moved): the fewest items that, taken out and
    put back, make the new order; the others keep theirs, relative to each other."""
    new = order(items, turn, now)
    runs = []                                         # runs[k]: the longest kept order ending at new[k]
    for k, i in enumerate(new):
        before = [r for r in runs if r[-1] < i]
        runs.append(max(before, key=len) + [i] if before else [i])
    kept = set(max(reversed(runs), key=len)) if runs else set()   # of equal ones: the later items stay
    name = lambda b: queuefile.readable(b) or b[0].strip()   # one whose title never closes: its first line
    return [items[i] for i in new], [(name(items[i]), i + 1, k + 1) for k, i in enumerate(new)
                                     if i not in kept and i != k]


def turn_key(path, lane):
    """Whose turn it is in state/queue-turns.json: the tools' queue (its folder, or its work.md) and the tests runner's
    (its folder, or its tests-work.md) have their own, else the lane's."""
    return {"work.md": "tools", "tools": "tools", "tests-work.md": "testfix", "tests": "testfix"}.get(
        os.path.basename(path), lane)


def folder_blocks(folder):
    """The item files of a queue folder as blocks of lines, by file name."""
    return [text.strip().split("\n") for _, text in queuedir.items_in(folder)]


def turns():
    """The record of state/queue-turns.json; started afresh, and said once in queue.log, when it is not there."""
    record = records.load(TURNS, None)
    if record is None:
        records.save(TURNS, EMPTY_TURNS)
        sys.stderr.write("queue turns: no state/queue-turns.json, starting at the first S\n")
        record = copy.deepcopy(EMPTY_TURNS)
    return record


def next_size(blocks, at, now):
    """The size that goes next in the ordered <blocks>: the first one the turns placed (a pinned, untagged or 3-day
    one is not); the slot's own when none."""
    free = plain(blocks)
    return next((bucket("\n".join(blocks[i])) for i in free if not overdue("\n".join(blocks[i]), now)),
                CYCLE[at % len(CYCLE)])


def sort(path, lanes):
    """Each list numbered and in the rule's order; what it did, a line each: each item numbered, each move, the next
    turn of a list that moved, an item that crossed 3 days (said once)."""
    text, said, waited = open(path).read(), [], []
    now, record = datetime.datetime.now(), turns()
    for lane in lanes:
        if queuefile.MARK[lane] not in text:
            continue
        text, loose = queuefile.numbered(text, lane)
        said += [f"numbered (it was a bullet): {t}" for t in loose]
        head, intro, items, tail = queuefile.read(text, lane)
        if turn_key(path, lane) not in ("tools", "testfix"):   # PR Watch's WORK.md: an item with no Queued line, its
            items, stamps = gitstamp.stamped(path, items)      # time from git (the other files had all theirs)
            said += [f"stamped from git: {t}" for t in stamps]
        trail = queuefile.closing(items)                # the blank lines that end the list stay at its end
        at = record.get(turn_key(path, lane), 0)
        waited += [(f"{os.path.basename(path)}/{lane}: ", queuefile.readable(items[i]))
                   for i in plain(items) if overdue("\n".join(items[i]), now)]
        items, moves = groomed(items, at, now)
        said += [f"{a} → {b} {t}" for t, a, b in moves] + ([f"turn {next_size(items, at, now)}"] if moves else [])
        if items:
            items[-1] += trail
        text = queuefile.write(head, intro, items, tail, lane)
    mine = tuple(f"{os.path.basename(path)}/{lane}: " for lane in lanes)
    mine_now = [prefix + t for prefix, t in waited]
    told = [x for x in record.get("said", []) if x.startswith(mine)]   # these lists' 3-day items said before
    if said:                                            # nothing said: the file as it was (the runner commits what it
        open(path, "w").write(text)                     # says)
    if told != mine_now:                                # one that left the list is forgotten, one new is kept
        records.update(TURNS, EMPTY_TURNS, lambda r: r.update(
            said=[x for x in r.get("said", []) if not x.startswith(mine)] + mine_now))
    return said + [f"waited 3 days: {t} goes next" for prefix, t in waited if prefix + t not in told]


def turn(path, lane, title):
    """The list's turn moved on past <title>, an item a runner started: each item of its size before it took a slot too.
    No change for a pinned or 3-day item, or one not in the list."""
    blocks = folder_blocks(path) if os.path.isdir(path) else queuefile.read(open(path).read(), lane)[2]
    key, free = turn_key(path, lane), plain(blocks)
    at = turns().get(key, 0)
    turned = laid(blocks, free, at, datetime.datetime.now())[1]
    k = next((n for n, i in enumerate(turned) if queuedir.title_of("\n".join(blocks[i])).rstrip(".") == title.rstrip(".")), None)
    if k is not None:
        records.update(TURNS, EMPTY_TURNS, lambda r: r.update({key: (at + k + 1) % len(CYCLE)}))


EMPTY = {"at": "", "dropped": [], "asks": []}


def load():
    return records.load(RECORD, EMPTY)


def save(record):
    records.save(RECORD, record)


def text_of(lane):
    """Where <lane> is, on origin/main: PR Watch's WORK.md (the tools' queue is a folder: queuedir.items)."""
    return subprocess.run(["git", "-C", REPO, "show", "origin/main:WORK.md"], capture_output=True, text=True).stdout


def find(lane, start):
    """The full title of the item of <lane> whose title starts so; None when none does."""
    if lane == "tools":
        name = queuedir.find("tools", start)
        return queuedir.title_in("tools", name) if name else None
    text, at = text_of(lane), "queue" if lane == "tools" else lane
    if queuefile.MARK[at] not in text:
        return None
    titles = map(queuefile.readable, queuefile.read(text, at)[2])
    return next((t for t in titles if t and t.startswith(start.rstrip("."))), None)


def drop(lane, start, why):
    title = find(lane, start)
    if not title:
        sys.exit(f"groom.py drop: no item of {lane} starts with {start!r}")
    if lane == "tools":                                 # its file deleted, the deletion on the `queue` branch
        with queuedir.locked():
            queuedir.remove("tools", queuedir.find("tools", start))
            queuedir.save(f"dropped: {title}")
    else:
        removal(INBOX[lane], title)                     # each runner applies it at its next look
    note("dropped", lane, title, why)
    print(f"dropped from {lane}: {title}")


def removal(folder, title):
    """Writes remove-groom-<the title's first 40 letters>.txt in <folder>, its line the title. A name already taken
    gets a number (-2, -3 …): a drop never writes over a removal still waiting (2026-10-08: two Bugs titles alike for
    40 letters, the second drop wrote over the first). The same title already waiting: that file is kept, no other."""
    stem, line = f"remove-groom-{records.slug(title)}", title.rstrip(".") + "\n"
    for path in glob.glob(os.path.join(folder, f"{stem}*.txt")):   # the same title waits, any number: kept
        if open(path).read() == line:
            return path
    return records.write_new(folder, stem, ".txt", line)


def note(kind, lane, title, why):
    records.append(RECORD, EMPTY, kind, {"list": lane, "title": title.rstrip("."), "why": why})


def begin(scope):
    """The record afresh for <scope>'s lists: the other scope's entries stay (its session may be running)."""
    def fresh(r):                                       # under the records lock: the other scope's session may write
        r["at"] = datetime.datetime.now().isoformat(timespec="seconds")
        for kind in ("dropped", "asks"):
            r[kind] = [x for x in r.get(kind, []) if x["list"] not in SCOPES[scope]]
    records.update(RECORD, EMPTY, fresh)


def summary(scope):
    r = load()
    r = {k: [x for x in r[k] if x["list"] in SCOPES[scope]] for k in ("dropped", "asks")}
    said = lambda xs: "; ".join(f"{x['title']} ({x['list']}: {x['why']})" for x in xs)
    return (f"{len(r['dropped'])} dropped" + (f": {said(r['dropped'])}" if r["dropped"] else "")
            + f" · {len(r['asks'])} asked" + (f": {said(r['asks'])}" if r["asks"] else ""))


def main(args):
    if args[:1] == ["sort"] and len(args) >= 3 and all(a in ("queue", "bugs") for a in args[2:]):
        for line in sort(args[1], args[2:]):
            print(line)
    elif args[:1] == ["turn"] and len(args) == 4 and args[2] in ("queue", "bugs"):
        turn(*args[1:])
    elif args[:1] == ["begin"] and len(args) == 2 and args[1] in SCOPES:
        begin(args[1])
    elif args[:1] == ["drop"] and len(args) == 4 and args[1] in LISTS:
        drop(*args[1:])
    elif args[:1] == ["ask"] and len(args) == 4 and args[1] in LISTS:
        note("asks", args[1], find(args[1], args[2]) or args[2], args[3])
    elif args[:1] == ["summary"] and len(args) == 2 and args[1] in SCOPES:
        print(summary(args[1]))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
