"""What the row and the card say of a delivery after the merge (own.py, card.py): at step "pr", the number of the PR
once finish.py saw it merge ("merged"); at step "done", the ticket's Jira status from the kept read ("jira": {"status",
"category", "subtask"}), so the row says "Closed in Jira · nothing for QA" or "Ready to Test in Jira"."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import finish, read, work  # noqa: E402


def facts(state_dir: str, key: str, step: str | None) -> dict:
    """{"merged": number} at step "pr" with its merge seen and the delivery not over, {"jira": {...}} at step "done"
    with the ticket in the kept read, else {}."""
    if step == "pr":
        entry = finish.kept(state_dir).get(key) or {}
        return {"merged": entry["merged"]["number"]} if entry.get("merged") and not entry.get("over") else {}
    if step == work.DONE:
        row = next((one for one in read.kept(state_dir).get("rows") or [] if one.get("key") == key), None)
        return {"jira": {name: row.get(name) for name in ("status", "category", "subtask")}} if row else {}
    return {}
