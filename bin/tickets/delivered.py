"""Whether a story built as itself is delivered, from what GitHub and Jira say now: every subtask is Done in Jira and
its PR (finish.json and its ledger) is merged or closed, or it never had one. Its answer is the story's "delivered"
in finish.json: the PRs that merged and the ones closed, in the subtasks' order. At least one merged: a story
with none has nothing delivered."""
from __future__ import annotations


def numbers(subtasks: list, entries: dict, done: set, number) -> dict | None:
    """{"merged": [numbers], "closed": [numbers]} once each of `subtasks` is in `done` (Jira's Done) and has an entry
    that is merged or over (looked at, with a PR or none), and one at least merged; else None. entries:
    {KEY: finish entry}; number(entry): the PR's number (finish.number())."""
    merged, closed = [], []
    for key in subtasks:
        entry = entries.get(key) or {}
        if key not in done or not (entry.get("merged") or entry.get("over")):
            return None
        if entry.get("closed"):
            closed.append(entry.get("pr"))
        else:
            merged.append(number(entry))
    merged, closed = [one for one in merged if one], [one for one in closed if one]
    return {"merged": merged, "closed": closed} if merged else None
