#!/usr/bin/python3
"""queue-insert.py <WORK.md> <position> <item file>: puts one item (its text without the number, lines after the
first indented by 3 spaces) at <position> in its list and renumbers it: the Bugs for an item tagged *(<size> · bug)*
(the list is made when WORK.md has none), else the Queue (runner/queuefile.py). One that cannot be queued: "not
queued: <why>" and exit 1."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import queuefile  # noqa: E402

path, position, item = sys.argv[1], int(sys.argv[2]), open(sys.argv[3]).read()
sys.stderr.write(queuefile.unconfirmed_warning(item))
try:
    text, lane, items = queuefile.insert(open(path).read(), position, item)
except queuefile.NotApplied as e:
    sys.exit(f"not queued: {e}")
open(path, "w").write(text)
for b in items:
    print(lane, queuefile.title(b))
