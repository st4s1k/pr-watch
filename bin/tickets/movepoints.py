"""Where a ticket's work stands, as Jira moves (move.py) see it: the points reached, [(key, point, words)] by the kept
read, the starts and the PRs PR Watch's sessions made (finish.json; not its read backs and delivered stories: Jira has
them). start: a session that runs (starts.py; the subtask it works on, and its story while the kept read has it in To Do; a start that kept "moved" before Jira moves came
moved already). pr: each ticket whose PR opened (finish.py's entry). merge: a ticket with a parent whose PR merged. story:
a ticket with no parent whose PR merged, and a story each of whose subtasks in the kept read is done or merged, one at
least by PR Watch's session. Nothing under a story that is not yours (family.foreign())."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import family, finish, read, search, starts  # noqa: E402

WORDS = {"start": "Its session started", "pr": "Its PR opened", "merge": "Its PR merged",
         "story": "Its last subtask merged"}
OWN = "Its PR merged"                                  # the "story" point of a ticket with no parent


def found(state_dir: str, merged: set) -> list:
    """[(key, point, words)] of the points reached now, in the order of a ticket's work (jiramoves.POINTS), none
    twice. `merged`: the keys whose "merge" move was seen before (finish.json's entry goes at `step done`)."""
    data = read.kept(state_dir)
    theirs = family.foreign(data)
    tickets = {row["key"]: row for row in [*(data.get("family") or []), *(data.get("rows") or [])]}
    entries = {key: entry for key, entry in finish.kept(state_dir).items()
               if entry.get("story") not in theirs and not entry.get("back")        # a read back: Jira has it
               and not (entry.get("delivered") and not entry.get("merged"))}        # a story delivered: so has it
    return [*_started(state_dir, tickets, theirs), *[(key, "pr", WORDS["pr"]) for key in entries],
            *_merged(entries, tickets), *_stories(tickets, theirs, {*merged, *_seen(entries)})]


def _started(state_dir: str, tickets: dict, theirs: set) -> list:
    found = []
    for story, record in starts.kept(state_dir).items():
        if not isinstance(record, dict) or record.get("state") != "started" or "moved" in record or story in theirs:
            continue
        key = record.get("key")
        if key:
            found.append((key, "start", WORDS["start"]))
        if key and story != key and (tickets.get(story) or {}).get("category") == search.TODO:
            found.append((story, "start", WORDS["start"]))
    return found


def _seen(entries: dict) -> set:
    return {key for key, entry in entries.items() if entry.get("merged")}


def _merged(entries: dict, tickets: dict) -> list:
    """The "merge" of each subtask whose PR merged, the "story" of each ticket with no parent whose PR merged."""
    found = []
    for key in _seen(entries):
        row = tickets.get(key)
        if row:
            found.append((key, "merge", WORDS["merge"]) if search.story(row) else (key, "story", OWN))
    return found


def _stories(tickets: dict, theirs: set, seen: set) -> list:
    """The story whose every subtask in `tickets` is done or in `seen`, one at least in `seen`."""
    subtasks = {}
    for key, row in tickets.items():
        if search.story(row):
            subtasks.setdefault(search.story(row), []).append(key)
    return [(story, "story", WORDS["story"]) for story, keys in subtasks.items()
            if story not in theirs and story in tickets and any(key in seen for key in keys)
            and all(key in seen or search.done(tickets[key]) for key in keys)]
