#!/usr/bin/python3
"""queue-add.py <name> <item file> [--dry-run]: puts a new queue item in the inbox at the place the queue rule gives it.

The item file holds the item's text as in WORK.md, no number (bold title first, then "*(<size> · <kind>)*", the
maintainer's words, Spec: ...); one the runner's apply could not read is refused with why. The place is counted
on the queue as the runner will see it at its next look: WORK.md of the build in progress (../pr-watch-work/dev), without
the item being built, with the inbox's pending removals and items applied.
The order is runner/groom.py's, the one the runner keeps the list in (Pinned items, then the rule: size ascending,
then kind; a new item goes after the ones of its own size and kind). Writes inbox/<NN>-<name>.item and prints the place and its neighbours."""
import glob
import os
import re
import subprocess
import sys

T = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(T, "runner"))
import groom  # noqa: E402   the list's order: the runner's and this, one function
import paths  # noqa: E402
import queuefile  # noqa: E402
DEV = paths.work("dev")


def title(text):
    return re.match(queuefile.BOLD, " ".join(text.split())).group(1)      # one that runs onto its next lines too


def lane_paths(lane):
    """(the build folder whose WORK.md counts, the inbox folder, the queue.log prefix of that lane's lines)."""
    if lane == "bugs":
        dev = paths.work("bugs")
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
    for ref in ([DEV, "HEAD:WORK.md"], [paths.REPO, "origin/main:WORK.md"]):
        texts.append(subprocess.run(["git", "-C", ref[0], "show", ref[1]], capture_output=True, text=True).stdout)
    texts += [open(f).read() for f in glob.glob(os.path.join(T, "inbox", "*.item")) + glob.glob(os.path.join(T, "inbox", "bugs", "*.item"))]
    return any("**" + t in x for t in PARK_UNTIL for x in texts)


STRINGS_SH = os.path.join(paths.REPO, "tests", "strings.sh")


def strings_pattern():
    """The pattern of tests/strings.sh, the check the commit hook and the suite run: read from it, so the two never differ."""
    try:
        with open(STRINGS_SH) as f:
            return next((m.group(1) for m in map(lambda l: re.search(r'git grep \$mode -n -i -E "([^"]+)"', l), f) if m), None)
    except OSError:
        return None


def scrub(text):
    """(text, how many): the strings of that check put out of the item, as it lands in WORK.md, which the check reads
    (2026-10-06: queued items quoting a repo's name failed a suite; 2026-10-19: the bug runner's queue commit was refused
    for a home path and a team repo's name and it sat idle two days). A home path becomes ~, a team repo "team-repo"."""
    found = strings_pattern()
    if not found:
        return text, 0
    text, count = re.subn(r"/Users/[^/\s`'\"]+", "~", text)    # a home path whatever the user, before the words are looked at
    done = 0

    def mark(m):                                          # the pattern's edges (the bare user id's) stay as they were
        nonlocal done
        done += 1
        word = m.group(0)
        lead = len(word) - len(word.lstrip("()[]{},;:. '\"/-"))
        tail = len(word) - len(word.rstrip("()[]{},;:. '\"/-"))
        return word[:lead] + ("…" if re.search(r"\d", word) else "team-repo") + word[len(word) - tail:]
    text = re.sub(found, mark, text, flags=re.I | re.M)
    return text, count + done


def with_record(name, text):
    """An item the errors triage queues (error-<id>) names its error record, so a commit or a removal that names it
    ends the record's Errors line whatever the item's title becomes (the maintainer, 2026-10-19: "are these always
    here?")."""
    m = re.fullmatch(r"error-([0-9a-f]+)", name)
    if not m or re.search(rf"(^|[^0-9a-f]){m.group(1)}([^0-9a-f]|$)", text):
        return text
    return text + f"\nError record: {m.group(1)}."


def main():
    args = [a for a in sys.argv[1:] if a not in ("--dry-run", "--force")]
    if len(args) != 2:
        sys.exit(__doc__)
    name, text = args[0], open(args[1]).read().strip()
    why = queuefile.unreadable(text)                   # read as the runner's apply will read it (2026-10-07)
    if why:
        sys.exit(f"not queued: {why}")
    text, scrubbed = scrub(with_record(name, text))
    if scrubbed:
        print(f"scrubbed {scrubbed} personal or company string{'s' if scrubbed != 1 else ''} (tests/run.sh's check)")
    if queuefile.unconfirmed(text) and "--force" not in sys.argv:
        sys.exit("not queued: a visible or behavioural item needs the maintainer's yes first: show a mockup or three lines "
                 "of what they will see, then add a line Confirmed: \"<their words>\" (memory settle-before-queue; "
                 "--force for a fix with no choice in it)")
    if name.startswith("flaky-") and flakes_parked():
        print("parked: named in flaky.log, not queued, until the in-place writes item and the suite's set-up item are on main")
        return
    lane = queuefile.lane_of(text)
    inbox = lane_paths(lane)[1]
    if groom.rank(text) is None:
        sys.exit(f"no *(size · kind)* tag in: {text[:80]}")
    place, items = groom.place(queue(lane), text)      # the list as the runner keeps it: its neighbours there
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


if __name__ == "__main__":
    main()
