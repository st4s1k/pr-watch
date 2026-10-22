"""What PR Watch's session on a story said, across the story and its subtasks: one session works them one after
another and reports each step and question under the ticket's own key (work.py, each in its own folder), while the
row and the card are its start's (starts.py). said() gives the row and the card one record: the newest step among
them, with that ticket's plan and its key ("on"), and every question asked or answered among them ("told"), each under
its key. A session on a subtask, or on a ticket with no subtask in a folder, says only its own.

Why: on 2026-10-16 a story's row said "Building · opening the draft PR" from 18:18 to the next morning, its card with
no box, while its session had asked under a subtask's key at 22:42 and waited for the maintainer."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import read, work  # noqa: E402

TOLD = ("question", "askedAt", "asked", "answer", "answeredAt", "answerHeld", "unsent")   # a question's, its answer's


def keys(state_dir: str, story: str, record: dict) -> list:
    """The tickets whose words are the session's: the one it works on; for a story built as itself, then its subtasks
    its guard took at the launch ("subtasks") and those of the kept read, each once it has a folder. A session on a
    subtask says only its own: the story's other subtasks get sessions of their own."""
    if record["key"] != story:
        return [record["key"]]
    worked, found = work.worked(state_dir), read.stories(state_dir)
    family = sorted(key for key in worked if found.get(key) == story)
    return list(dict.fromkeys([story, *(key for key in (*(record.get("subtasks") or []), *family) if key in worked)]))


def said(state_dir: str, story: str, record: dict) -> dict:
    """work.record() of the ticket with the newest step among keys() (the one it works on when none is newer), with
    "on": its key, "told": [{"key", the TOLD names}] of each ticket that asks or has your answer, in keys()' order,
    and "every": the criteria of each ticket's plan in that order, the story's first (a finished story's Plan)."""
    records = {key: work.record(state_dir, key) for key in keys(state_dir, story, record)}
    newest = max(records, key=lambda key: records[key].get("stepAt") or "")   # a tie: the first, its own
    told = [{"key": key, **{name: one[name] for name in TOLD if one.get(name)}}
            for key, one in records.items() if one.get("question") or one.get("answer")]
    every = [one for record_ in records.values() for one in (record_.get("plan") or {}).get("criteria") or []]
    return dict(records[newest], on=newest, told=told, every=every)


def asking(said: dict, key: str | None) -> list:
    """[{"key", "question"}] of the questions open among them; said: said(), or work.record() of ticket `key`."""
    told = said.get("told")
    if told is None:
        return [{"key": key, "question": said["question"]}] if said.get("question") else []
    return [{"key": one["key"], "question": one["question"]} for one in told if one.get("question")]
