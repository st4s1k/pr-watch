"""What the row and the card say of a delivery after the merge (own.py, card.py): at step "pr", the number of the PR
once finish.py saw it merge ("merged"); at step "done", the ticket's Jira status from the kept read ("jira": {"status",
"category", "subtask"}), so the row says "Closed in Jira · nothing for QA" or "Ready to Test in Jira"."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import finish, read, work  # noqa: E402


def facts(state_dir: str, key: str, step: str | None, row_of: str | None = None) -> dict:
    """{"merged": number} at step "pr" with its merge seen and the delivery not over, {"jira": {...}} at step "done"
    with the kept read's row of `row_of` (the ticket the row is of; `key` when none), else {}. `key` is the ticket whose
    step it is: a story built as itself says its own Jira status, not its last subtask's."""
    if step == "pr":
        entry = finish.kept(state_dir).get(key) or {}
        return {"merged": entry["merged"]["number"]} if entry.get("merged") and not entry.get("over") else {}
    if step == work.DONE:
        row = next((one for one in read.kept(state_dir).get("rows") or [] if one.get("key") == (row_of or key)), None)
        return {"jira": {name: row.get(name) for name in ("status", "category", "subtask")}} if row else {}
    return {}
