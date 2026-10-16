"""A draft a question of PR Watch's session names (a jira-comment-*.md, or any .md in the ticket's folder): the card
shows its text in a fold under the question, with Copy, and the question names it by its file name, never by its
path (the files sit under the ticket folder, owned by the sessions' macOS user: a path alone reaches nobody). Seen
2026-10-16: the maintainer answered a question naming tickets/<KEY>/jira-comment-<KEY>.md "can't find the draft".
The maintainer said yes (2026-10-16) to: its text in a fold under the question, Copy next to it, no bare path.

named() finds them in a question's text, shown() puts them on a card's open questions; read() is GET
/api/tickets/draft's answer: the text of one, by its ticket's key and its file name, only inside that ticket's
folder."""
from __future__ import annotations

import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import keys, work  # noqa: E402

PATH = re.compile(r"[\w./~$-]*?([\w.-]+\.md)\b")      # a .md file named in a question: its path, then its name
COMMENT = re.compile(r"jira-comment-[\w.-]*\.md")      # a comment's draft, as the jira-ticket skill names it
LONGEST = 200_000                                      # bytes of a draft read
GONE = "Draft not found: {name}"


def named(state_dir: str, key: str, text: str) -> tuple:
    """(the question's text with each draft's path cut to its name, [{"key", "name"}] of each draft it names, once):
    a .md in the folder of ticket `key`, or of the ticket a path names (".../<KEY>/x.md"), or a jira-comment-*.md,
    there or gone. Another .md (a repo's README.md) stays as it is."""
    found, cut = [], text
    for match in PATH.finditer(text or ""):
        path, name = match.group(0), match.group(1)
        owner = _owner(path, key)
        if not (COMMENT.fullmatch(name) or _there(state_dir, owner, name) or owner != key):
            continue
        if not any(one["name"] == name and one["key"] == owner for one in found):
            found.append({"key": owner, "name": name})
        cut = cut.replace(path, name, 1)
    return cut, found


def shown(state_dir: str, card: dict) -> dict:
    """The card (card.card()) with each question it asks (no answer yet) named(): its text, and its "drafts"."""
    def one(asked: dict) -> dict:
        if asked.get("answer") is not None:
            return asked
        text, found = named(state_dir, asked["key"], asked["text"])
        return dict(asked, text=text, **({"drafts": found} if found else {}))
    return dict(card, questions=[one(asked) for asked in card.get("questions") or []])


def read(state_dir: str, key: str, name: str) -> tuple:
    """GET /api/tickets/draft {"key", "name"}: (200, {"ok", "name", "text"}); (404, GONE) for one not there; (400) for
    a key that is no Jira key, or a name that is no .md file name ("..", a folder in it)."""
    if not keys.KEY.fullmatch(key or "") or not _plain(name):
        return 400, {"ok": False, "message": "Name a ticket's key and a draft's file name"}
    folder = os.path.realpath(work.folder(state_dir, key))
    path = os.path.realpath(os.path.join(folder, name))
    if os.path.dirname(path) != folder or not os.path.isfile(path):
        return 404, {"ok": False, "message": GONE.format(name=name)}
    try:
        with open(path, encoding="utf-8", errors="replace") as source:
            return 200, {"ok": True, "name": name, "text": source.read(LONGEST)}
    except OSError:
        return 404, {"ok": False, "message": GONE.format(name=name)}


def _plain(name: str) -> bool:
    """A file name of a draft: a .md name with no folder in it, and no "..": never a path out of the folder."""
    return bool(name) and name.endswith(".md") and os.path.basename(name) == name and ".." not in name \
        and not name.startswith(".")


def _owner(path: str, key: str) -> str:
    """The ticket whose folder `path` is in: the key of its last folder when that is a Jira key, else `key`."""
    parts = path.split("/")
    folder = parts[-2] if len(parts) > 1 else ""
    return folder if keys.KEY.fullmatch(folder) else key


def _there(state_dir: str, key: str, name: str) -> bool:
    try:
        return os.path.isfile(os.path.join(work.folder(state_dir, key), name))
    except ValueError:
        return False
