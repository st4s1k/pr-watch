#!/usr/bin/python3
"""gitstamp.py: an item with no "Queued:" line gets one from git, the time its title first came into the file (the
maintainer, 2026-10-21: "Items already queued get their stamp once, from git"). inbox-apply.py stamps only the items
that come in; the ones already in WORK.md had none and never took the 3-day jump. groom.py's sort calls it at every
apply, so a list is stamped once, in the runner's own queue commit; then only an item with no stamp costs a look.

The title is looked up as it stands on the item's first line (a title that runs onto the next line: its first part),
without its final ".": `git log --reverse -S<title> -- <file>`, the first commit's time in local time. Not found (no
git, or the title not yet committed): no stamp, looked up again at the next sort."""
import datetime
import os
import re
import subprocess

import queuefile

FIRST = re.compile(r"^(?:\d+\.|[-*]) \*\*(.*?\S)(?:\*\*|$)")   # the title's part on the item's first line


def first_seen(path, title):
    """When <title> first came into the file at <path>, as "YYYY-MM-DD HH:MM" local time; None when git has no such
    commit."""
    run = subprocess.run(["git", "-C", os.path.dirname(os.path.abspath(path)), "log", "--reverse", "-S" + title,
                          "--format=%ct", "--", os.path.basename(path)], capture_output=True, text=True)
    lines = run.stdout.split("\n") if run.returncode == 0 else []
    if not lines or not lines[0].strip():
        return None
    return f"{datetime.datetime.fromtimestamp(int(lines[0])):%Y-%m-%d %H:%M}"   # git's seconds, in local time


def stamped(path, items):
    """(<items> with a "Queued:" line from git on each that had none, the titles stamped). <items>: a list's blocks
    (queuefile.read), each a list of lines; the line goes after the item's last line that is not blank."""
    out, titles = [], []
    for block in items:
        m = FIRST.match(block[0]) if block else None
        title = m.group(1) if m else ""
        at = title and not queuefile.QUEUED.search("\n".join(block)) and first_seen(path, title.rstrip("."))
        if not at:
            out.append(block)
            continue
        end = max(i for i, line in enumerate(block) if line.strip()) + 1
        out.append(block[:end] + [f"   Queued: {at}"] + block[end:])
        titles.append(queuefile.readable(block) or title)
    return out, titles
