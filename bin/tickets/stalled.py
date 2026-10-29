"""A subtask left at its plan with no session, started again once what it needs is done. A story's integration-test
subtask was started before the subtask with the code they test; its session saw the order could not work and ended,
and the story's session took the code subtask. That one merged, yet nothing started the tests: it was neither among
the story's "waiting" nor a To Do ticket, so its row said "No session on it." with no button. Such a subtask
(stalled()) goes after the waiting ones once every subtask it needs is merged or closed (ready()); until then its row
says what it waits for (lines()). A subtask that was stopped, or that you claimed, is never one of them."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import card, family, finish, order, read, search, states, triage, work  # noqa: E402

PARKED = ("plan", "waits")                             # the steps a subtask is left at with no session


def stalled(state_dir: str, key: str, held: dict | None) -> bool:
    """Whether ticket `key` was left at its plan (PARKED) with no session of the story's on it: `held`, the story's
    record, is on another ticket (or none). One you stopped is not."""
    return (states.step_entry(state_dir, key).get("state") in PARKED and (held or {}).get("key") != key
            and not work.record(state_dir, key).get("stopped"))


def unmet(state_dir: str, key: str, row: dict) -> list:
    """The keys, sorted, that ticket `key` needs and that are not merged or closed yet: what Jira says it needs
    (search.needs()), what Jira's links of the plan name (triage.after()) and the subtask it waits for."""
    needs = {*search.needs(row), *triage.after(state_dir).get(key, ()),
             *filter(None, [states.step_entry(state_dir, key).get("waitsFor")])}
    done, entries = read.done_keys(state_dir), finish.kept(state_dir)
    return sorted(one for one in needs if one not in done and not any((entries.get(one) or {}).get(name)
                                                                     for name in ("merged", "closed")))


def parked(state_dir: str, kept: dict, story: str, held: dict | None) -> list:
    """The rows of the story's open subtasks of yours that stalled() holds and that are not in the record's line
    ("waiting"), in the order the session takes them."""
    _, left = family.of(kept, story)
    line = (held or {}).get("waiting") or []
    rows = [row for row in left if stalled(state_dir, row["key"], held) and row["key"] not in line]
    return [next(one for one in rows if one["key"] == key) for key in
            order.ordered([row["key"] for row in rows], kept.get("rows") or [], triage.after(state_dir))]


def ready(state_dir: str, kept: dict, story: str, held: dict | None) -> list:
    """The keys of parked() with nothing left to wait for (unmet())."""
    return [row["key"] for row in parked(state_dir, kept, story, held) if not unmet(state_dir, row["key"], row)]


def lines(state_dir: str, kept: dict, story: str, held: dict, holding: bool) -> dict:
    """{key: its row's words} of the parked() subtasks that wait: for the first subtask they need that is not merged
    or closed, else, while the story's session holds its ticket (holding), for that one; none for one with nothing
    to wait for (its row has Start)."""
    shown = {}
    for row in parked(state_dir, kept, story, held):
        first = (unmet(state_dir, row["key"], row) or [held["key"] if holding else ""])[0]
        if first:
            shown[row["key"]] = {"kind": "waits", "tone": "", "label": card.NOT_YOU, "text": f"it waits for {first}.",
                                 "title": f"PR Watch's session takes it once {first} is merged or closed"}
    return shown
