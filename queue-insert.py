#!/usr/bin/python3
"""queue-insert.py <WORK.md> <position> <item file>: puts one item (its text without the number, lines after the
first indented by 3 spaces) at <position> in the Queue and renumbers it. Run only while the runner is stopped."""
import re
import sys

path, position, item = sys.argv[1], int(sys.argv[2]), open(sys.argv[3]).read().rstrip("\n").split("\n")
text = open(path).read()
head, rest = text.split("## Queue (in order)\n", 1)
queue, tail = rest.split("\n## Later", 1)
intro, items, cur = [], [], None
for line in queue.split("\n"):
    if re.match(r"\d+\. \*\*", line):
        cur = [line]; items.append(cur)
    elif cur is not None:
        cur.append(line)
    else:
        intro.append(line)
new_title = re.match(r"\*\*(.+?)\*\*", item[0]).group(1)
assert not any(new_title in b[0] for b in items), "already queued"
items.insert(position - 1, ["0. " + item[0]] + ["   " + l.strip() for l in item[1:]])
if items[-1] and items[-1][-1].strip() and position - 1 == len(items) - 1:
    pass
out = []
for n, block in enumerate(items, 1):
    pad = " " * (len(str(n)) + 2)
    out += [re.sub(r"^\d+\.", f"{n}.", block[0])] + [re.sub(r"^ {3,4}", pad, l) if l.strip() else l for l in block[1:]]
open(path, "w").write(head + "## Queue (in order)\n" + "\n".join(intro + out) + "\n## Later" + tail)
for line in out:
    m = re.match(r"(\d+)\. \*\*(.+?)\*\*", line)
    if m:
        print(m.group(1), m.group(2))
