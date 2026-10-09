"""The ids of a private review's findings (bin/selfreview.py's record): f1, f2, … A new finding, of a pass or one the
review adds on the local work (bin/localreview.py), numbers on from the highest id the record has, open or fixed. So
it never takes the id of one the record lists as fixed, nor what was said about that one (the thread feature's
talk.json). Once a fixed one has left the record, its id may come again: the thread's reviewed() tells the talk
apart."""
from __future__ import annotations

import re
import sys
from typing import Any, Dict

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed


def last_id(record: Dict[str, Any]) -> int:
    """The highest number of the record's finding ids, open or fixed (f2: 2; none: 0)."""
    return max((int(item["id"][1:]) for item in (record.get("findings") or []) + (record.get("fixed") or [])
                if isinstance(item, dict) and re.fullmatch(r"f\d+", str(item.get("id")))), default=0)
