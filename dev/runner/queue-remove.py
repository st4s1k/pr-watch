#!/usr/bin/python3
"""queue-remove.py <WORK.md> <title start>...: drops the items whose bold title starts so, from the Bugs, the Queue
or Waiting for the maintainer, and renumbers that list (runner/queuefile.py). One not there: "not dropped: not
found: <title start>" and exit 1, the file as it was."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import queuefile  # noqa: E402

path, starts = sys.argv[1], sys.argv[2:]
try:
    text = queuefile.remove(open(path).read(), starts)
except queuefile.NotApplied as e:
    sys.exit(f"not dropped: {e}")
open(path, "w").write(text)
