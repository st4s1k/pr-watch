"""A queued PR's card, from its held record (bin/reviews/held.py): the hold in force, the one that ends last, as the
card's own key: planUntil (Claude's plan limit, until its reset) or usageWait ({limit, until, prompt}: a limit of
Settings' Usage tab). Empty while nothing holds the PR."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Any, Dict

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews import held, usagehold  # noqa: E402


def of(config: Dict[str, Any], key: str, now: datetime) -> Dict[str, Any]:
    found = held.in_force(config, key, now)
    if not found:
        return {}
    if found["reason"] == "limit":
        return {"planUntil": found["until"]}
    return usagehold.wait(key, found) if found["reason"] == "usage" else {}
