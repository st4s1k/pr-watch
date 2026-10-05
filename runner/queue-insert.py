#!/usr/bin/python3
"""queue-insert.py <WORK.md> <position> <item file>: puts one item (its text without the number, lines after the
first indented by 3 spaces) at <position> in its list and renumbers it: the Bugs for an item tagged *(<size> · bug)*
(the list is made when WORK.md has none), else the Queue (runner/queuefile.py)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import queuefile  # noqa: E402

path, position, item = sys.argv[1], int(sys.argv[2]), open(sys.argv[3]).read()
lane = queuefile.lane_of(item.split("\n", 1)[0])
text = queuefile.ensure_bugs(open(path).read())
head, intro, items, tail = queuefile.read(text, lane)
block = queuefile.block_of(item)
new = queuefile.title(block)
assert not any(new in b[0] for b in items), "already queued"
items.insert(position - 1, block)
open(path, "w").write(queuefile.write(head, intro, items, tail))
for b in items:
    print(lane, queuefile.title(b))
