"""Who is on a ticket: what keeps PR Watch from starting on it (first(); the row says it in view.py's words). Resume
leaves out its own session's branch and PR (start.py: skip). The facts are {key: {kind: what}}: the dashboard gives
your PR, your session, your WORK.md and a teammate's PR (`on`, dashboard/mytickets.py); this plugin adds your claims
(claims.py) and the branches on origin (branches.py). A ticket's first kind of KINDS is the one that counts. A story's
claim, session and WORK.md hold its subtasks too (FROM_STORY): a ticket is keyed by its story, and PR Watch starts one
session per story."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import branches, claims  # noqa: E402

KINDS = ("pr", "session", "claim", "work", "teammate", "branch")   # in the order a row picks
FROM_STORY = {"claim", "session", "work"}


def facts(state_dir: str, theirs: dict) -> dict:
    """{key: {kind: what}}: the dashboard's facts (`theirs`), with your claims and the branches on origin."""
    found = {key: {"claim": claim} for key, claim in claims.kept(state_dir).items()}
    for key, listed in branches.kept(state_dir).items():
        found.setdefault(key, {})["branch"] = listed
    for key, given in theirs.items():
        found.setdefault(key, {}).update(given)
    return found


def first(found: dict, key: str, story: str | None = None, skip: tuple = ()) -> tuple | None:
    """(kind, what, None) of the first kind of KINDS on the ticket, or (kind, what, story) when it is on its story
    (FROM_STORY); None: nobody. story: a subtask's story (search.story()), else None; skip: kinds that do not count."""
    own, held = found.get(key) or {}, (found.get(story) or {}) if story and story != key else {}
    for kind in (kind for kind in KINDS if kind not in skip):
        if kind in own:
            return kind, own[kind], None
        if kind in FROM_STORY and kind in held:
            return kind, held[kind], story
    return None
