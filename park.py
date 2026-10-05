#!/usr/bin/python3
"""park.py <WORK.md> <subject> <why> <build> <parked dir>: takes a queue item out of the queue and lists it under
"Waiting for the maintainer", so the runner goes on with the next one.

The item is the queue item whose bold title starts <subject> (a build's commit subject starts with its item's title)
or that <subject> starts. Its text goes to <parked dir>/<slug>.item, in the inbox's format: moving that file into
inbox/ (with a position) puts it back. Prints the item's title and slug, tab-separated; exit 1 when no item matches."""
import datetime
import os
import re
import sys

path, subject, why, build, parked = sys.argv[1:6]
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


def title(block):
    return re.match(r"\d+\. \*\*(.+?)\*\*", block[0]).group(1)


found = [b for b in items if subject.startswith(title(b)) or title(b).startswith(subject)]
if not found:
    sys.exit(1)
block = found[0]
name = title(block)
slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:48].rstrip("-")

os.makedirs(parked, exist_ok=True)
body = [re.sub(r"^\d+\. ", "", block[0])] + block[1:]
while body and not body[-1].strip():
    body.pop()
open(os.path.join(parked, slug + ".item"), "w").write("\n".join(body) + "\n")

out = []
for n, b in enumerate([b for b in items if b is not block], 1):
    pad = " " * (len(str(n)) + 2)
    out += [re.sub(r"^\d+\.", f"{n}.", b[0])] + [re.sub(r"^ {3,4}", pad, l) if l.strip() else l for l in b[1:]]

day = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")
where = f"its build is `refs/parked/{slug}` ({build})" if build != "-" else "nothing was built"
entry = (f"- **{name}** Parked by the queue runner on {day}: {why}; {where}. Its text: "
         f"`~/Workspace/pr-watch-tools/parked/{slug}.item` (into `inbox/` with a position puts it back).")
before, waiting = head.split("## Waiting for the maintainer\n", 1)
waiting = re.sub(r"\A\n*Nothing\.\n", "\n", waiting)
waiting = waiting.rstrip("\n") + "\n" + entry + "\n\n"
waiting = re.sub(r"\A\n+", "\n", waiting)
open(path, "w").write(before + "## Waiting for the maintainer\n" + waiting
                      + "## Queue (in order)\n" + "\n".join(intro + out) + "\n## Later" + tail)
print(f"{name}\t{slug}")
