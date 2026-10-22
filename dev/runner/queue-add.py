#!/usr/bin/python3
"""queue-add.py <name> <item file> [--dry-run] [--force] [--lane app|bugs|tools|tests]: puts a new queue item in its
queue at the place the queue rule gives it. --lane tools: the dev tools' queue, a file in dev/queue/tools/ (runner/queuedir.py:
committed and pushed on the `queue` branch, main never moves), for an item of the runners, the board or the usage code;
it needs the size tag, gets a Queued: line, and an item with its title already there is refused. --lane tests: the tests
runner's queue (inbox/tests/, dev/tests-work.md), for a failing test. Another lane is refused (exit 2). The app's
lanes still use the inbox until the queue folder takes them (work.md: the queue is a folder of item files).

The item file holds the item's text as in WORK.md, no number (bold title first, then "*(<size> · <kind>)*", the
maintainer's words, Spec: ...); one the runner's apply could not read is refused with why. The place is counted
on the queue as the runner will see it at its next look: WORK.md of the build in progress (../pr-watch-work/dev), without
the item being built, with the inbox's pending removals and items applied.
The order is runner/groom.py's, the one the runner keeps the list in (Pinned items, then the rule: by turns over
size, S S S M M L, from the list's saved turn). A fold by remove+add keeps the oldest part's Queued: line. Writes inbox/<NN>-<name>.item and prints the place and its neighbours."""
import datetime
import glob
import os
import re
import subprocess
import sys

T = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(T, "runner"))
import groom  # noqa: E402   the list's order: the runner's and this, one function
import paths  # noqa: E402
import queuedir  # noqa: E402
import queuefile  # noqa: E402
import stringscrub  # noqa: E402
DEV = paths.work("dev")


def title(text):
    return re.match(queuefile.BOLD, " ".join(text.split())).group(1)      # one that runs onto its next lines too


TESTS = "testfix"                                         # the tests runner's lane (--lane tests): tmux, folders, turn
NOUN = {"bugs": "bugs ", TESTS: "tests ", "tools": "tools "}                  # what the place line says before "place", by lane
TAGS = ("[bugs] ", "[testfix] ")                          # the other lanes' queue.log prefixes the feature runner's leaves out


def lane_paths(lane):
    """(the build folder whose queue file counts, the inbox folder, the queue.log prefix of that lane's lines)."""
    if lane in ("bugs", TESTS):
        dev = paths.work(lane)
        inbox = os.path.join(T, "inbox", "bugs" if lane == "bugs" else "tests")
        return (dev if os.path.isdir(dev) else DEV), inbox, f"[{lane}] "
    return DEV, os.path.join(T, "inbox"), ""


def listed(dev, lane):
    """The lane's list in its file at the build folder's HEAD (runner/queuefile.py: the Bugs, the Queue; the tests
    runner's own file has its Queue only, none yet: empty)."""
    if lane == TESTS:
        shown = subprocess.run(["git", "-C", dev, "show", "HEAD:dev/tests-work.md"], capture_output=True, text=True)
        return queuefile.read(shown.stdout, "queue")[2] if queuefile.MARK["queue"] in shown.stdout else []
    work = subprocess.run(["git", "-C", dev, "show", "HEAD:WORK.md"], capture_output=True, text=True, check=True).stdout
    return queuefile.read(queuefile.ensure_bugs(work), lane)[2]


def queue(lane="queue"):
    """The lane's list as the runner will see it at its next look (runner/queuefile.py: the Bugs or the Queue)."""
    dev, inbox, prefix = lane_paths(lane)
    items = [re.sub(r"^\d+\. ", "", "\n".join(b).strip()) for b in listed(dev, lane)]
    log = open(paths.QUEUE_LOG).read().splitlines()
    starts = [l.split("start: ", 1)[1].split(" (while")[0].rstrip(".") for l in log
              if f" {prefix}start: " in l and (prefix or not any(t in l for t in TAGS))]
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
    texts += [open(f).read() for f in glob.glob(os.path.join(T, "inbox", "*.item")) + glob.glob(os.path.join(T, "inbox", "bugs", "*.item")) +
              glob.glob(os.path.join(T, "inbox", "tests", "*.item"))]
    return any("**" + t in x for t in PARK_UNTIL for x in texts)


def scrub(text):
    """(text, how many): stringscrub.scrub on this clone's tests/strings.sh."""
    return stringscrub.scrub(text, paths.REPO)


def with_record(name, text):
    """An item the errors triage queues (error-<id>) names its error record, so a commit or a removal that names it
    ends the record's Errors line whatever the item's title becomes (the maintainer, 2026-10-19: "are these always
    here?")."""
    m = re.fullmatch(r"error-([0-9a-f]+)", name)
    if not m or re.search(rf"(^|[^0-9a-f]){m.group(1)}([^0-9a-f]|$)", text):
        return text
    return text + f"\nError record: {m.group(1)}."


def lane_flag(argv):
    """(argv without --lane and its value, the lane named or ''): a lane that is none of the four exits 2 naming them."""
    if "--lane" not in argv:
        return argv, ""
    at = argv.index("--lane")
    lane = argv[at + 1] if at + 1 < len(argv) else ""
    if lane not in queuedir.LANES:
        print(f"queue-add.py: --lane {lane!r} is none of {', '.join(queuedir.LANES)}", file=sys.stderr)
        sys.exit(2)
    return argv[:at] + argv[at + 2:], lane


def add_tools(name, text, dry):
    """The dev tools' item as a file in dev/queue/tools/: its Queued: line written, its place counted on the files as
    the runner will read them (the saved turn), committed and pushed on the `queue` branch; the place printed."""
    if not groom.queued(text):
        text += f"\nQueued: {datetime.datetime.now():%Y-%m-%d %H:%M}"
    if not queuedir.ensure():
        sys.exit("not queued: the queue folder dev/queue is not there (see queue.log)")
    found = queuedir.items("tools")
    same = next((n for n, t in found if queuedir.title_of(t).rstrip(".") == title(text).rstrip(".")), None)
    if same:
        sys.exit(f"not queued: already queued as {same}.item")
    turn = groom.turns().get("tools", 0)
    now_order = groom.order([t.split("\n") for _, t in found], turn)
    place, items = groom.place([found[i][1].strip() for i in now_order], text, turn)
    before = title(items[place - 2]) if place > 1 else "(top)"
    after = title(items[place - 1]) if place <= len(items) else "(end)"
    print(f"{NOUN['tools']}place {place} of {len(items) + 1}: after {before!r}, before {after!r}")
    if dry:
        return
    with queuedir.locked():
        got = queuedir.add("tools", name, text)
        queuedir.save(f"added: {title(text)}")
    print("wrote", os.path.join("dev", "queue", "tools", got + ".item"))


def main():
    argv, lane = lane_flag(sys.argv[1:])
    tests = lane == "tests"
    args = [a for a in argv if a not in ("--dry-run", "--force")]
    if len(args) != 2:
        sys.exit(__doc__)
    with open(args[1]) as f:
        name, text = args[0], queuefile.unbulleted(f.read().strip())     # a "- " before the bold title is dropped
    why = queuefile.unreadable(text)                   # read as the runner's apply will read it (2026-10-07)
    if why:
        sys.exit(f"not queued: {why}")
    text, scrubbed = scrub(with_record(name, text))
    if scrubbed:
        print(stringscrub.said(scrubbed))
    if queuefile.unconfirmed(text) and "--force" not in sys.argv:
        sys.exit("not queued: a visible or behavioural item needs the maintainer's yes first: show a mockup or three lines "
                 "of what they will see, then add a line Confirmed: \"<their words>\" (memory settle-before-queue; "
                 "--force for a fix with no choice in it)")
    if name.startswith("flaky-") and flakes_parked():
        print("parked: named in flaky.log, not queued, until the in-place writes item and the suite's set-up item are on main")
        return
    if groom.rank(text) is None:
        sys.exit(f"no *(size · kind)* tag in: {text[:80]}")
    if lane == "tools":
        return add_tools(name, text, "--dry-run" in sys.argv)
    lane = TESTS if tests else queuefile.lane_of(text)
    inbox = lane_paths(lane)[1]
    place, items = groom.place(queue(lane), text, groom.turns().get(lane, 0))   # the list as the runner keeps it, from its turn
    before = title(items[place - 2]) if place > 1 else "(top)"
    after = title(items[place - 1]) if place <= len(items) else "(end)"
    print(f"{NOUN.get(lane, '')}place {place} of {len(items) + 1}: after {before!r}, before {after!r}")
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
