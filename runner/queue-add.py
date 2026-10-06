#!/usr/bin/python3
"""queue-add.py <name> <item file> [--dry-run]: puts a new queue item in the inbox at the place the queue rule gives it.

The item file holds the item's text as in WORK.md (bold title, then "*(<size> · <kind>)*", the maintainer's words,
Spec: ...). The place is counted on the queue as the runner will see it at its next look: WORK.md of the build in
progress (../pr-watch-dev), without the item being built, with the inbox's pending removals and items applied.
Rule (DECISIONS): size ascending (S, M, L, XL), then kind (bug, behaviour, feature, docs, polish); a new item goes
after the ones of its own size and kind. Writes inbox/<NN>-<name>.item and prints the place and its neighbours."""
import glob
import os
import re
import subprocess
import sys

T = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(T, "runner"))
import paths  # noqa: E402
import queuefile  # noqa: E402
DEV = os.path.expanduser("~/Workspace/pr-watch-dev")
SIZES, KINDS = ["S", "M", "L", "XL"], ["bug", "behaviour", "feature", "docs", "polish"]
TAG = re.compile(r"\*\((S|M|L|XL) · (\w+)\)\*")


def rank(text):
    m = TAG.search(text)
    if not m:
        sys.exit(f"no *(size · kind)* tag in: {text[:80]}")
    last = text.lstrip().startswith("**Move-out:")      # after every visible item (the maintainer, 2026-10-06:
    return last, SIZES.index(m.group(1)), KINDS.index(m.group(2))   # "yes reorder the queue, move-outs last")


def title(text):
    return re.match(r"\*\*(.+?)\*\*", text.strip()).group(1)


def lane_paths(lane):
    """(the build folder whose WORK.md counts, the inbox folder, the queue.log prefix of that lane's lines)."""
    if lane == "bugs":
        dev = os.path.expanduser("~/Workspace/pr-watch-bugs")
        return (dev if os.path.isdir(dev) else DEV), os.path.join(T, "inbox", "bugs"), "[bugs] "
    return DEV, os.path.join(T, "inbox"), ""


def queue(lane="queue"):
    """The lane's list as the runner will see it at its next look (runner/queuefile.py: the Bugs or the Queue)."""
    dev, inbox, prefix = lane_paths(lane)
    work = subprocess.run(["git", "-C", dev, "show", "HEAD:WORK.md"], capture_output=True, text=True, check=True).stdout
    work = queuefile.ensure_bugs(work)
    items = [re.sub(r"^\d+\. ", "", "\n".join(b).strip()) for b in queuefile.read(work, lane)[2]]
    log = open(paths.QUEUE_LOG).read().splitlines()
    starts = [l.split("start: ", 1)[1].split(" (while")[0].rstrip(".") for l in log
              if f" {prefix}start: " in l and (prefix or "[bugs] " not in l)]
    building = starts[-1] if starts else None             # the item being built leaves the queue before the next look
    items = [i for i in items if not (building and title(i).rstrip(".") == building)]
    for f in sorted(glob.glob(os.path.join(inbox, "remove-*.txt"))):
        start = open(f).read().splitlines()[0].strip()
        items = [i for i in items if not title(i).startswith(start.rstrip("."))]
    for f in sorted(glob.glob(os.path.join(inbox, "*.item"))):
        pos = int(os.path.basename(f).split("-", 1)[0])
        items.insert(pos - 1, open(f).read().strip())
    return items


# DECISIONS "A flaky test is a bug", 2026-10-05: until both of these are on main, a new flaky test is only named in
# flaky.log, not queued (the maintainer: "if it is a perpetual loop of spawning bugs, what's the point", then "yes do
# all three"). Parked while either title is in the build's WORK.md, main's, or the inbox.
PARK_UNTIL = ("Tests never write a file a running app reads in place", "The test suite sets up once per class")


def flakes_parked():
    texts = []
    for ref in ([DEV, "HEAD:WORK.md"], [os.path.join(os.path.dirname(DEV), "pr-watch"), "origin/main:WORK.md"]):
        texts.append(subprocess.run(["git", "-C", ref[0], "show", ref[1]], capture_output=True, text=True).stdout)
    texts += [open(f).read() for f in glob.glob(os.path.join(T, "inbox", "*.item")) + glob.glob(os.path.join(T, "inbox", "bugs", "*.item"))]
    return any("**" + t in x for t in PARK_UNTIL for x in texts)


def unconfirmed(text):
    """True for an item that changes what the maintainer sees or what runs by itself (not a bug, not a move-out) and
    carries no Confirmed: line (the maintainer, 2026-10-06: "yes" to queue-add refusing it, after four builds were
    stopped or redone in one evening on items queued before the look or behaviour was settled)."""
    m = TAG.search(text)
    if not m or m.group(2) == "bug" or text.lstrip().startswith("**Move-out:"):
        return False
    return "Confirmed:" not in text


RUN_SH = os.path.expanduser("~/Workspace/pr-watch/tests/run.sh")


def scrub(text):
    """(text, how many): each personal or company string of tests/run.sh's check ("no personal or company strings in
    tracked files") put as "…": an item lands in WORK.md, which that check reads (2026-10-06: queued items quoting a
    repo's name failed v1.87.5's suite). The pattern is read from run.sh itself, so the two never differ."""
    try:
        found = next((m.group(1) for m in map(lambda l: re.search(r'git grep -n -i -E "([^"]+)"', l), open(RUN_SH)) if m), None)
    except OSError:
        found = None
    if not found:
        return text, 0
    count = 0

    def mark(m):                                          # the pattern's edges (the bare user id's) stay as they were
        nonlocal count
        count += 1
        word = m.group(0)
        lead = len(word) - len(word.lstrip("()[]{},;:. '\"/-"))
        tail = len(word) - len(word.rstrip("()[]{},;:. '\"/-"))
        return word[:lead] + "…" + word[len(word) - tail:]
    return re.sub(found, mark, text, flags=re.I | re.M), count


def main():
    args = [a for a in sys.argv[1:] if a not in ("--dry-run", "--force")]
    if len(args) != 2:
        sys.exit(__doc__)
    name, text = args[0], open(args[1]).read().strip()
    text, scrubbed = scrub(text)
    if scrubbed:
        print(f"scrubbed {scrubbed} personal or company string{'s' if scrubbed != 1 else ''} (tests/run.sh's check)")
    if unconfirmed(text) and "--force" not in sys.argv:
        sys.exit("not queued: a visible or behavioural item needs the maintainer's yes first: show a mockup or three lines "
                 "of what they will see, then add a line Confirmed: \"<their words>\" (memory settle-before-queue; "
                 "--force for a fix with no choice in it)")
    if name.startswith("flaky-") and flakes_parked():
        print("parked: named in flaky.log, not queued, until the in-place writes item and the suite's set-up item are on main")
        return
    lane = queuefile.lane_of(text.split("\n", 1)[0])
    inbox = lane_paths(lane)[1]
    items, mine = queue(lane), rank(text)
    place = 1 + sum(1 for i in items if rank(i) <= mine)
    before = title(items[place - 2]) if place > 1 else "(top)"
    after = title(items[place - 1]) if place <= len(items) else "(end)"
    print(f"{'bugs ' if lane == 'bugs' else ''}place {place} of {len(items) + 1}: after {before!r}, before {after!r}")
    if "--dry-run" not in sys.argv:
        # pending items at or after this place move one down, so the runner (it applies them in file-name order,
        # each at its number) puts them where they were counted
        os.makedirs(inbox, exist_ok=True)
        for f in sorted(glob.glob(os.path.join(inbox, "*.item")), reverse=True):
            pos, rest = os.path.basename(f).split("-", 1)
            if int(pos) >= place:
                os.rename(f, os.path.join(inbox, f"{int(pos) + 1:02d}-{rest}"))
        out = os.path.join(inbox, f"{place:02d}-{name}.item")
        open(out, "w").write(text + "\n")
        print("wrote", out)


main()
