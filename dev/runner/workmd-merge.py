#!/usr/bin/python3
"""Git merge driver for pr-watch's WORK.md when the two runners' items meet (run-queue.sh: the feature runner changes
the Queue, the bug runner the Bugs): workmd-merge.py %O %A %B. Section by section ("## " headers): the side that
changed a section gives it; both the same: that; both differently: git merge-file on the whole file, as without this
driver (exit 1 on a conflict); but "## In progress" both changed: each runner's Next line from the side that changed it
(nextline.py). The result goes to %A."""
import re
import subprocess
import sys

import nextline


def sections(text):
    """[(header, text)] in order; the part before the first "## " has header ""."""
    parts = re.split(r"(?m)^(?=## )", text)
    return [((p.split("\n", 1)[0] if p.startswith("## ") else ""), p) for p in parts if p]


base_p, ours_p, theirs_p = sys.argv[1:4]
base, ours, theirs = (dict(sections(open(p).read())) for p in (base_p, ours_p, theirs_p))
order = [h for h, _ in sections(open(ours_p).read())]
for h, _ in sections(open(theirs_p).read()):              # a section only the other side has: after its neighbour there
    if h not in order and h not in base:
        prev = [x for x, _ in sections(open(theirs_p).read())]
        i = prev.index(h)
        before = next((x for x in reversed(prev[:i]) if x in order), None)
        order.insert(order.index(before) + 1 if before is not None else 0, h)
out = []
for h in order:
    b, o, t = base.get(h), ours.get(h), theirs.get(h)
    if o == t or t == b:
        part = o
    elif o == b:
        part = t
    else:                                                  # "## In progress": each runner's Next line (nextline.py)
        part = nextline.merge(b, o, t) if h == "## In progress" else None
        if part is None:
            sys.exit(subprocess.run(["git", "merge-file", ours_p, base_p, theirs_p]).returncode and 1)
    if part is not None:
        out.append(part)
open(ours_p, "w").write("".join(out))
