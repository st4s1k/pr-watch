#!/usr/bin/python3
"""Git merge driver for pr-watch's CHANGELOG.md, used by run-queue.sh when it replays a queue item over a release
commit: changelog-merge.py %O %A %B. The result (written to %A) is the other side's file (%A: main, with the
release) plus the "### " sections the item (%B) added under "## Unreleased" (those not in %O), on top of Unreleased."""
import re
import sys


def unreleased(text):
    """The '### ' sections under '## Unreleased', as (title, text) in order."""
    m = re.search(r'^## Unreleased\n(.*?)(?=^## |\Z)', text, re.S | re.M)
    if not m:
        return []
    return [(s.split('\n', 1)[0], s.rstrip('\n') + '\n\n') for s in re.split(r'(?m)^(?=### )', m.group(1)) if s.startswith('### ')]


base, ours, theirs = (open(p).read() for p in sys.argv[1:4])
known = {title for title, _ in unreleased(base)}
new = ''.join(body for title, body in unreleased(theirs) if title not in known)
if new:
    if re.search(r'^## Unreleased\n', ours, re.M):
        at = re.search(r'^## Unreleased\n\n?', ours, re.M).end()
        ours = ours[:at] + new + ours[at:]
    else:
        at = re.search(r'^## ', ours, re.M).start()
        ours = ours[:at] + '## Unreleased\n\n' + new + ours[at:]
open(sys.argv[2], 'w').write(ours)
