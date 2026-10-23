"""What the row and the card say of a delivery after the merge (own.py, card.py): at step "pr" or "finishing", the number
of the PR once finish.py saw it merge ("merged"). The ticket's status in Jira is the row's own status line, not read here."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import finish  # noqa: E402


def facts(state_dir: str, key: str, step: str | None) -> dict:
    """{"merged": number} at step "pr" or "finishing" with its merge seen and the delivery not over, else {}. `key` is the
    ticket whose step it is."""
    if step not in ("pr", "finishing"):
        return {}
    entry = finish.kept(state_dir).get(key) or {}
    return {"merged": entry["merged"]["number"]} if entry.get("merged") and not entry.get("over") else {}
