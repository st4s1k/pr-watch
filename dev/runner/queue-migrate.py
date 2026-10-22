#!/usr/bin/python3
"""queue-migrate.py tools: the dev tools' queue moves into dev/queue/tools/, once (the maintainer, 2026-10-21: "queue as a
folder, ok"). Every item of work.md's Queue as main has it on GitHub, with the tools' inbox put on it first (inbox/tools/:
the removals taken out, the new items in), becomes one file <slug>.item: its words unchanged, the number before its title
dropped, so its Pinned and Queued lines stay. An inbox item with no Queued line gets one from its file's time. The counts
before and after go in queue.log; a count that does not match removes the files made and exits 1: nothing moved. The
inbox files used go to inbox/tools/done/. An item whose title is in the folder already is not written twice. Nothing
left to move (work.md on main has no Queue, the inbox has no file): "already moved", exit 0. Else it prints "moved <N>"
(N may be 0: the Queue is still in work.md, so the runner takes it out). Goes in the next part of the queue folder, once every lane has moved."""
import datetime
import glob
import os
import re
import shutil
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402
import queuedir  # noqa: E402
import queuefile  # noqa: E402

INBOX = os.path.join(paths.ROOT, "inbox", "tools")
MARKER = "migrated-tools.txt"                              # in the queue branch once the Queue's items were written


def work_text():
    """work.md as main has it on GitHub, '' when git has none."""
    shown = subprocess.run(["git", "-C", paths.ROOT, "show", "origin/main:./work.md"], capture_output=True, text=True)
    return shown.stdout


def queue_texts(text):
    """The Queue's items as texts: the number before the title dropped, the rest as written."""
    if queuefile.MARK["queue"] not in text:
        return []
    blocks = queuefile.read(queuefile.numbered(text, "queue")[0], "queue")[2]      # an item written as a bullet is read too
    return [re.sub(r"^\d+\. ", "", "\n".join(b).strip()) for b in blocks if queuefile.readable(b)]


def stamped(path, text):
    """An inbox item with its Queued: line (from the file's time when it has none)."""
    if queuefile.QUEUED.search(text):
        return text
    when = datetime.datetime.fromtimestamp(os.path.getmtime(path))
    return text.rstrip("\n") + f"\nQueued: {when:%Y-%m-%d %H:%M}"


def inbox_items():
    """[(path, text)] of the inbox's .item files, in file-name order, a "- " before the title dropped."""
    found = []
    for path in sorted(glob.glob(os.path.join(INBOX, "*.item"))):
        text = queuefile.unbulleted(read(path).strip())
        found.append((path, stamped(path, text)))
    return found


def read(path):
    with open(path) as f:
        return f.read()


def removals():
    """The title starts the inbox's remove-*.txt files name."""
    lines = [read(f).strip().splitlines() for f in sorted(glob.glob(os.path.join(INBOX, "remove-*.txt")))]
    return [l[0].strip().rstrip(".") for l in lines if l]


def planned(text):
    """The texts to write: the Queue's items (not again once the marker says they were) and the inbox's, the removed
    ones and those in the folder already out."""
    gone = removals()
    have = [queuedir.title_of(t).rstrip(".") for _, t in queuedir.items("tools")]
    again = os.path.exists(os.path.join(queuedir.ROOT, MARKER))       # moved before: work.md's Queue only waits to go
    texts = ([] if again else queue_texts(text)) + [t for _, t in inbox_items()]
    return [t for t in texts if not any(queuedir.title_of(t).startswith(g) for g in gone)
            and queuedir.title_of(t).rstrip(".") not in have]


def migrate(text):
    """(the files written, the count planned). The files are taken back when they are not as many as planned."""
    texts, before = planned(text), len(queuedir.items("tools"))
    written = [queuedir.add("tools", queuedir.slug(queuedir.title_of(t)), t) for t in texts]
    queuedir.say(f"migration of the tools' queue: {len(texts)} planned, {len(written)} written")
    if len(queuedir.items("tools")) != before + len(texts):
        for name in written:
            if os.path.exists(queuedir.path_of("tools", name)):
                os.remove(queuedir.path_of("tools", name))
        queuedir.say("migration of the tools' queue: the counts differ: nothing moved")
        return [], len(texts)
    return written, len(texts)


def move_inbox():
    """The inbox files used, to inbox/tools/done/."""
    os.makedirs(os.path.join(INBOX, "done"), exist_ok=True)
    for f in glob.glob(os.path.join(INBOX, "*.item")) + glob.glob(os.path.join(INBOX, "remove-*.txt")):
        shutil.move(f, os.path.join(INBOX, "done", os.path.basename(f)))


def main(args):
    if args != ["tools"]:
        sys.exit(__doc__)
    if not queuedir.ensure():
        sys.exit("queue-migrate.py: the queue folder is not there (see queue.log)")
    queuedir.sync()                                      # the branch as origin has it: another Mac may have moved it
    text = work_text()
    if queuefile.MARK["queue"] not in text and not glob.glob(os.path.join(INBOX, "*.item")) + glob.glob(os.path.join(INBOX, "remove-*.txt")):
        print("already moved")
        return
    with queuedir.locked():                              # the runner's sync waits: no half-made folder is committed
        written, planned_count = migrate(text)
        if not written and planned_count:
            sys.exit(f"queue-migrate.py: {planned_count} items planned, the folder did not match: nothing moved")
        move_inbox()
        with open(os.path.join(queuedir.ROOT, MARKER), "w") as f:
            f.write("The tools' queue moved out of work.md and the tools' inbox into dev/queue/tools/.\n")
        queuedir.save(f"migrated: {len(written)} items from work.md and the tools' inbox")
    print(f"moved {len(written)}")


if __name__ == "__main__":
    main(sys.argv[1:])
