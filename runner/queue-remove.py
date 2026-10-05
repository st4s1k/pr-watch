#!/usr/bin/python3
"""queue-remove.py <WORK.md> <title start>...: drops the queue items whose bold title starts so, renumbers."""
import re
import sys

path, starts = sys.argv[1], sys.argv[2:]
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
keep = [b for b in items if not any(re.match(r"\d+\. \*\*" + re.escape(s), b[0]) for s in starts)]
assert len(keep) == len(items) - len(starts), "not found: " + ", ".join(starts)
out = []
for n, block in enumerate(keep, 1):
    pad = " " * (len(str(n)) + 2)
    out += [re.sub(r"^\d+\.", f"{n}.", block[0])] + [re.sub(r"^ {3,4}", pad, l) if l.strip() else l for l in block[1:]]
open(path, "w").write(head + "## Queue (in order)\n" + "\n".join(intro + out) + "\n## Later" + tail)
