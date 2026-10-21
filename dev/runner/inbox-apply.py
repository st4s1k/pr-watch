#!/usr/bin/python3
"""inbox-apply.py <WORK.md> <inbox folder> [queue]: puts the inbox in WORK.md, for the runner's apply (runner/ts/inbox.ts);
with queue, every item in the Queue (the tools' work.md, which has no Bugs list).
First the removals (remove-<name>.txt: its first line, the title start of an item to drop), then the items
(<NN>-<name>.item, each at its place NN), as runner/queuefile.py reads them. A file applied stays in the inbox: the
runner moves it to <inbox>/done/ once its change is on main (2026-10-07: a build cut by the usage limit took five
changes with it, their files already in done); one that is not moves there at once as <name>.failed.

A removal and an item written within 10 minutes of each other are applied both or neither (2026-10-07 03:26: an
item failed beside the removal of the item it replaced; the removal went through and the queue lost that item).

Each item lands with the strings of tests/strings.sh put out of it (runner/stringscrub.py, as queue-add.py does): the
commit hook refuses them, and one hand-written item naming a team repo held the whole queue commit for three hours
(2026-10-19).

An item with no "Queued: <time>" line gets one as it lands: the 3-day jump of runner/groom.py counts from it.

Prints one line per file: what was applied, for the runner's commit ("dropped <title start>", or the item's title),
then a tab and the file's name; or why not, for queue.log ("not queued: <file>: <why>", "not dropped: <file>:
<why>")."""
import datetime
import glob
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import queuefile  # noqa: E402
import stringscrub  # noqa: E402

MOMENT = 600                                          # seconds: files written this close came from the same moment
LANE = "queue" if sys.argv[3:4] == ["queue"] else None   # every item in the Queue: the tools' work.md
REPO = ""                                             # the repo WORK.md is in (main()): whose strings check it meets


def drop(text, f):
    lines = open(f).read().splitlines()
    if not lines or not lines[0].strip():
        raise queuefile.NotApplied("its first line is empty: no title to drop")
    start = lines[0].strip()
    return queuefile.remove(text, [start]), "dropped " + start


def put(text, f):
    pos, (item, scrubbed) = os.path.basename(f).split("-", 1)[0], stringscrub.scrub(open(f).read(), REPO)
    if scrubbed:                                      # an item written straight into the inbox (2026-10-19)
        sys.stderr.write(f"{os.path.basename(f)}: {stringscrub.said(scrubbed)}\n")   # to queue.log
    if not pos.isdigit():
        raise queuefile.NotApplied("its name does not start with its place (<NN>-<name>.item)")
    if not queuefile.QUEUED.search(item):             # the stamp the 3-day jump counts from
        item = item.rstrip("\n") + f"\nQueued: {datetime.datetime.now():%Y-%m-%d %H:%M}"
    return queuefile.insert(text, int(pos), item, LANE)[0], queuefile.title(queuefile.block_of(item.strip()))


def apply(text, files, held):
    """(text, {file: what was applied}, {file: why not}): each file not held, the removals first."""
    done, failed = {}, {}
    for f in files:
        if f in held:
            continue
        try:
            text, done[f] = (drop if is_removal(f) else put)(text, f)
        except queuefile.NotApplied as e:
            failed[f] = str(e)
        except Exception as e:                        # any other error: this file's, never the whole inbox's
            failed[f] = f"{type(e).__name__}: {e}"
    return text, done, failed


def is_removal(f):
    return os.path.basename(f).startswith("remove-")


def same_moment(a, b):
    """A removal and an item written within MOMENT of each other."""
    return is_removal(a) != is_removal(b) and abs(os.path.getmtime(a) - os.path.getmtime(b)) <= MOMENT


def held_by(f):
    return f"held: {os.path.basename(f)} from the same moment was not {'dropped' if is_removal(f) else 'queued'}"


def repo_of(path):
    """The repo WORK.md is in: its tests/strings.sh is the one the queue commit's hook runs."""
    ran = subprocess.run(["git", "-C", os.path.dirname(os.path.abspath(path)), "rev-parse", "--show-toplevel"],
                         capture_output=True, text=True)
    return ran.stdout.strip() if ran.returncode == 0 else os.path.dirname(os.path.abspath(path))


def main():
    global REPO
    path, inbox = sys.argv[1], sys.argv[2]
    REPO = repo_of(path)
    files = sorted(glob.glob(os.path.join(inbox, "remove-*.txt"))) + sorted(glob.glob(os.path.join(inbox, "*.item")))
    before = open(path).read()
    held = {}
    while True:                                       # each hold can make another fail (its old item stays queued)
        text, done, failed = apply(before, files, held)   # and holds its own partners too
        more = {g: held_by(f) for g in done for f in [*failed, *held] if same_moment(g, f)}
        if not more:
            break
        held.update(more)
    if text != before:
        open(path, "w").write(text)
    os.makedirs(os.path.join(inbox, "done"), exist_ok=True)
    for f in files:
        name = os.path.basename(f)
        if f in done:
            print(f"{done[f]}\t{name}")                 # left in the inbox until the change is on main
            if not is_removal(f):
                sys.stderr.write(queuefile.unconfirmed_warning(open(f).read()))   # to queue.log, as queue-insert.py
            continue
        print(f"not {'dropped' if is_removal(f) else 'queued'}: {name}: {failed.get(f) or held[f]}")
        os.rename(f, os.path.join(inbox, "done", name + ".failed"))


main()
