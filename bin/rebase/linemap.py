"""Where a line of a file at one head is at another (git diff -U0 between them): a private review's finding follows
main's changes when the review moves to a rebased head (steps.py's review, bin/myprs/selfcarry.py), or to a push of the
work it read (bin/localreview.py)."""
from __future__ import annotations

import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402


def line_map(where: str, old: str, new: str, path: str, line: int) -> int:
    """Where line `line` of `path` at `old` is at `new` (git diff -U0 between them: main's changes moved it); a line
    main changed itself goes to the start of that change."""
    code, out, _ = git.run(where, "diff", "-U0", "--no-color", "--no-ext-diff", old, new, "--", path, timeout=60)
    if code:
        return line
    shift = 0
    for found in re.finditer(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", out, re.M):
        a, b, c, d = (int(found.group(n)) if found.group(n) is not None else 1 for n in (1, 2, 3, 4))
        if (b and line < a) or (not b and line <= a):
            break
        if b and line < a + b:
            return max(c, 1)
        shift = (c + d if d else c + 1) - (a + b if b else a + 1)
    return line + shift
