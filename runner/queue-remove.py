#!/usr/bin/python3
"""queue-remove.py <WORK.md> <title start>...: drops the items whose bold title starts so, from the Bugs, the Queue
or Waiting for the maintainer, and renumbers that list (runner/queuefile.py)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import queuefile  # noqa: E402

path, starts = sys.argv[1], sys.argv[2:]
text, found = open(path).read(), 0
for lane in ("bugs", "queue", "waiting"):
    if queuefile.MARK[lane] not in text:
        continue
    head, intro, items, tail = queuefile.read(text, lane)
    keep = [b for b in items if not any(queuefile.title(b).startswith(s) for s in starts)]
    found += len(items) - len(keep)
    text = queuefile.write(head, intro, keep, tail, lane)
assert found == len(starts), "not found: " + ", ".join(starts)
open(path, "w").write(text)
