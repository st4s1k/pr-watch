#!/usr/bin/python3
"""park.py <WORK.md> <subject> <why> <build> <parked dir> [--anyway]: takes a queue item out of the queue and lists
it under "Waiting for the maintainer", so the runner goes on with the next one.

The item is the queue item whose bold title starts <subject> (a build's commit subject starts with its item's title)
or that <subject> starts, in the tests runner's queue (dev/tests-work.md beside it) first, then WORK.md's. Its text goes to <parked dir>/<slug>.item, in the inbox's format: moving that file into
inbox/ (with a position) puts it back. Prints the item's title and slug, tab-separated; exit 1 when no item matches.
--anyway: no item matching is no failure: <subject> itself goes under Waiting for the maintainer and nothing leaves
the queue (a build whose item left the queue meanwhile, kept at refs/parked)."""
import datetime
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import queuefile  # noqa: E402

path, subject, why, build, parked = sys.argv[1:6]
anyway = sys.argv[6:7] == ["--anyway"]
text = open(path).read()


def named(whole, lane):
    """(head, intro, items, tail, the item <subject> names or None) of that list of <whole>."""
    head, intro, items, tail = queuefile.read(whole, lane)
    found = [b for b in items if subject.startswith(queuefile.title(b)) or queuefile.title(b).startswith(subject)]
    return head, intro, items, tail, found[0] if found else None


block = None
tests_path = os.path.join(os.path.dirname(os.path.abspath(path)), "dev", "tests-work.md")   # the tests runner's queue
tests = open(tests_path).read() if os.path.exists(tests_path) else ""
if queuefile.MARK["queue"] in tests:                   # its own file first: a copy left in the Bugs goes by removal
    head, intro, items, tail, block = named(tests, "queue")
if block is None:
    tests_path = None
    for lane in ("queue", "bugs"):                     # the item, in the Queue or the Bugs
        if queuefile.MARK[lane] in text:
            head, intro, items, tail, block = named(text, lane)
            if block:
                break
if block is None and not anyway:
    sys.exit(1)
name = queuefile.title(block) if block else subject
slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:48].rstrip("-")

if block:
    os.makedirs(parked, exist_ok=True)
    body = [re.sub(r"^\d+\. ", "", block[0])] + block[1:]
    while body and not body[-1].strip():
        body.pop()
    open(os.path.join(parked, slug + ".item"), "w").write("\n".join(body) + "\n")
    kept = queuefile.write(head, intro, [b for b in items if b is not block], tail)
    if tests_path:                                      # its own file; WORK.md only gets the Waiting entry below
        open(tests_path, "w").write(kept)
    else:
        text = kept

day = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")
where = f"its build is `refs/parked/{slug}` ({build})" if build != "-" else "nothing was built"
shown = os.path.relpath(parked, os.path.dirname(os.path.dirname(os.path.abspath(parked))))   # dev/parked: from the clone
inbox = os.path.join(os.path.dirname(shown), "inbox", "tests" if tests_path else "")
its = (f"Its text: `{shown}/{slug}.item` (into `{inbox.rstrip('/')}/` with a position puts it back)."
       if block else "No queue item had this title any more: nothing left the queue.")
entry = f"- **{name}** Parked by the queue runner on {day}: {why}; {where}. {its}"
before, rest = text.split("## Waiting for the maintainer\n", 1)
at = rest.index("\n## ")
waiting, after = rest[:at + 1], rest[at + 1:]
waiting = re.sub(r"\A\n*Nothing\.\n", "\n", waiting)
waiting = waiting.rstrip("\n") + "\n" + entry + "\n\n"
waiting = re.sub(r"\A\n+", "\n", waiting)
open(path, "w").write(before + "## Waiting for the maintainer\n" + waiting + after)
print(f"{name}\t{slug}")
