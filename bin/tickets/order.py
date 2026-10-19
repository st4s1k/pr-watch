"""The order PR Watch's session on a story takes the subtasks that wait for it: blockers first, then Jira's rank (the
order of the kept read). A waiting subtask that another waiting one is blocked by, or depends on, goes before it; a
loop of blocks goes by rank. A key the read no longer has goes last, in the order it waited."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import search  # noqa: E402


def ordered(keys: list, rows: list) -> list:
    """`keys` in the order the session takes them. rows: the kept read's (search.row()), in Jira's rank."""
    rank = {row["key"]: place for place, row in enumerate(rows)}
    blockers = {row["key"]: search.needs(row) for row in rows}
    known = sorted((key for key in dict.fromkeys(keys) if key in rank), key=rank.__getitem__)
    taken = []
    while known:
        free = next((key for key in known if not blockers[key] & (set(known) - {key})), known[0])
        taken.append(free)
        known.remove(free)
    return taken + [key for key in dict.fromkeys(keys) if key not in rank]
