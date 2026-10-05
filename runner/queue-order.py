#!/usr/bin/python3
"""queue-order.py <WORK.md> <order file>: reorders the Queue by the order file's lines "<size> <kind> <title start>"
(one per item, in the wanted order), tags each item "*(<size> · <kind>)*" after its bold title, renumbers. Items the
order file does not name keep their relative order at the end. Run only while the runner is stopped."""
import re
import sys

path, order = sys.argv[1], [l.split(" ", 2) for l in open(sys.argv[2]).read().splitlines() if l.strip()]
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
title = lambda b: re.match(r"\d+\. \*\*(.+?)\*\*", b[0]).group(1)
picked, left = [], list(items)
for size, kind, start in order:
    match = [b for b in left if title(b).startswith(start)]
    assert len(match) == 1, (start, [title(b) for b in match])
    block = match[0]; left.remove(block)
    block[0] = re.sub(r"(\*\*[^*]+\*\*)( \*\([^)]*\)\*)?", lambda m: f"{m.group(1)} *({size} · {kind})*", block[0], count=1)
    picked.append(block)
out = []
for n, block in enumerate(picked + left, 1):
    pad = " " * (len(str(n)) + 2)
    out += [re.sub(r"^\d+\.", f"{n}.", block[0])] + [re.sub(r"^ {3,4}", pad, l) if l.strip() else l for l in block[1:]]
open(path, "w").write(head + "## Queue (in order)\n" + "\n".join(intro + out) + "\n## Later" + tail)
for line in out:
    m = re.match(r"(\d+)\. \*\*(.+?)\*\*( \*\(.*?\)\*)?", line)
    if m:
        print(m.group(1), m.group(2), m.group(3) or "")
