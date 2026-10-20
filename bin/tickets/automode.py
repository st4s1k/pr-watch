"""How far PR Watch goes on a started ticket, asked in Start's dialog: "Build it, then I decide" (its PRs wait for you
in My PRs) or "Fully automatic" (its PRs get Auto-fix and Auto-push at first sight). The choice is the story record's
"full" (starts.py); the last one is kept in <state_dir>/tickets/startmode.json {"full": bool}, the dialog's default and
what a start with no dialog (Plan, Resume of an old record) takes. A story record's "prs" are the PRs of the story
seen so far, "<repo>#<PR>", so a flip of the choice reaches them (flip())."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from tickets import fields, starts  # noqa: E402

FILE = "startmode.json"


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def last(state_dir: str) -> bool:
    """The choice made in the dialog last; False (Build it, then I decide) before the first."""
    return files.read_json(path(state_dir)).get("full") is True


def remember(state_dir: str, full: bool) -> None:
    files.write_json(path(state_dir), {"full": full is True})


def full(state_dir: str, story: str) -> bool:
    """True when the story's record says Fully automatic."""
    return (starts.kept(state_dir).get(story) or {}).get("full") is True


def fully_automatic(state_dir: str, story: str | None) -> bool:
    """True while PR Watch's own session holds the story (its start kept with its session) and it is Fully automatic."""
    return bool(story) and full(state_dir, story or "") and bool((starts.kept(state_dir).get(story) or {}).get("session"))


def story_of(state_dir: str, repo: str, keys: set) -> str | None:
    """The story whose session works in `repo` and whose tickets (its key, its record's key, the subtask before it and its subtasks) meet
    `keys`, else None."""
    for story, record in starts.kept(state_dir).items():
        if isinstance(record, dict) and record.get("repo") == repo \
                and keys & {story, record.get("key"), record.get("after"), *(record.get("subtasks") or [])}:
            return story
    return None


def _change(state_dir: str, story: str, change) -> dict:
    """The story's record changed by `change(record) -> record` under starts.settle(); the new record, {} with none."""
    while True:
        record = starts.kept(state_dir).get(story)
        if not record:
            return {}
        changed = change(dict(record))
        if changed == record or starts.settle(state_dir, story, record, changed):
            return changed


def adopt(state_dir: str, story: str, pr_key: str) -> None:
    """The PR "<repo>#<PR>" is one of the story's, kept in its record's "prs"."""
    _change(state_dir, story, lambda record: dict(record, prs=sorted({*(record.get("prs") or []), pr_key})))


def flip(state_dir: str, story: str, on: bool) -> list:
    """The story is Fully automatic (`on`) or not; the PRs "<repo>#<PR>" of it seen so far."""
    return list(_change(state_dir, story, lambda record: dict(record, full=on)).get("prs") or [])


def adopt_prs(state_dir: str, repo: str, found: dict) -> set:
    """The PRs of `repo` seen at first sight, `found` {number: the ticket keys of its branch and title}: each is
    adopted by its story (story_of()); the "<repo>#<PR>" of those whose story is Fully automatic."""
    full_prs = set()
    for number, keys in found.items():
        story = story_of(state_dir, repo, keys)
        if story:
            pr_key = f"{repo}#{number}"
            adopt(state_dir, story, pr_key)
            if full(state_dir, story):
                full_prs.add(pr_key)
    return full_prs
