"""The asks of a ticket's session for a ticket: kept in <state_dir>/newticket/needed.json as {id: {id, key, story, what,
why, session, notes, at, count, state, chat, how, created, told, hidden, withdrawn}}. The session only says one is needed
(`pr-watch-ctl.sh ticket-needed`); My tickets shows the ask, and Open a ticket… or Chat about it opens the New ticket
chat with the ask as its context (spec.py), seeded as a subtask of the story assigned to you (seed()).
state: open, chat (a chat drafts it), created (the key in `created`; `told` once the asking session heard it; `hidden`
once you closed its line), not needed, withdrawn (its session took the work in a PR of its own ticket; `withdrawn` holds why,
by, at). An ask in "chat" whose chat ended with nothing created reads as open again."""
import os
import sys
import uuid
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import api as chat  # noqa: E402
from core import files  # noqa: E402
from newticket import draft  # noqa: E402

MAX_LINE = 300                                         # characters of the what and of the why
LIVE = ("open", "chat")                                # an ask that waits for the chat or its end


def _path(state_dir: str) -> str:
    return os.path.join(state_dir, draft.FOLDER, "needed.json")


def _all(state_dir: str) -> Dict[str, Dict[str, Any]]:
    return files.read_json(_path(state_dir))


def _edit(state_dir: str, change) -> Any:
    """`change(asks)` run on all the asks under the lock, then written: what it returned."""
    with files.locked(_path(state_dir)):
        asks = _all(state_dir)
        answer = change(asks)
        files.write_json(_path(state_dir), asks)
        return answer


def _line(name: str, text: str) -> str:
    text = str(text).strip()
    if "\n" in text or not 1 <= len(text) <= MAX_LINE:
        raise ValueError(f"{name} is one line of 1 to {MAX_LINE} characters")
    return text


def _same(text: str) -> str:
    return " ".join(text.lower().split())


def ask(state_dir: str, key: str, story: str, what: str, why: str, session: str, notes: str, at: str) -> Tuple[Dict[str, Any], bool]:
    """(the ask, True when it is asked again): the same key and the same what (case and spaces folded) in an open ask, or
    one in a chat, counts one more. Raises ValueError, with why, for words that are not a key and two lines."""
    if not draft.KEY.fullmatch(str(key)):
        raise ValueError("the key is a ticket key such as SHOP-12")
    what, why = _line("--what", what), _line("--why", why)

    def keep(asks):
        same = next((one for one in asks.values() if one["key"] == key and one["state"] in LIVE and _same(one["what"]) == _same(what)), None)
        if same:
            same["count"] += 1
            return same, True
        found = {"id": uuid.uuid4().hex[:8], "key": key, "story": story or key, "what": what, "why": why, "session": session, "notes": notes,
                 "at": at, "count": 1, "state": "open", "chat": "", "how": "", "created": "", "told": False, "hidden": False}
        asks[found["id"]] = found
        return found, False
    return _edit(state_dir, keep)


def get(state_dir: str, ask_id: str) -> Optional[Dict[str, Any]]:
    return _all(state_dir).get(ask_id)


def _reads(state_dir: str, found: Dict[str, Any]) -> Dict[str, Any]:
    """The ask as it reads now: one in a chat whose chat ended with nothing created is open again."""
    if found["state"] == "chat":
        record = chat.get(state_dir, found["chat"])
        if not record or record["state"] == "ended":
            return dict(found, state="open")
    return found


def listed(state_dir: str) -> List[Dict[str, Any]]:
    """The asks to show, oldest first: open, in a chat, and created until you hide the line."""
    shown = [_reads(state_dir, one) for one in _all(state_dir).values()]
    return sorted([one for one in shown if one["state"] in LIVE or (one["state"] == "created" and not one["hidden"])],
                  key=lambda one: (one["at"], one["id"]))


def _set(state_dir: str, ask_id: str, only: Tuple[str, ...] = (), **fields: Any) -> Optional[Dict[str, Any]]:
    """The ask with `fields` set, None when there is none or (`only` given) it is not in one of the states `only` names."""
    def change(asks):
        found = asks.get(ask_id)
        if not found or (only and found["state"] not in only):
            return None
        found.update(fields)
        return dict(found)
    return _edit(state_dir, change)


def pick(state_dir: str, ask_id: str, how: str) -> Optional[Dict[str, Any]]:
    """How the chat starts, "open" (draft at once) or "chat" (talk first): the ask with `how` kept, unless a chat of it
    runs, whose first press stays."""
    def change(asks):
        found = asks.get(ask_id)
        if not found or found["state"] not in LIVE:
            return None
        if _reads(state_dir, found)["state"] != "chat":
            found["how"] = how
        return dict(found)
    return _edit(state_dir, change)


def chatting(state_dir: str, ask_id: str, chat_id: str, how: str) -> Optional[Dict[str, Any]]:
    return _set(state_dir, ask_id, state="chat", chat=chat_id, how=how)


def dismiss(state_dir: str, ask_id: str) -> Optional[Dict[str, Any]]:
    """Not needed, for an ask that waits; the line of a created one is hidden (its key is still told)."""
    return _set(state_dir, ask_id, ("created",), hidden=True) or _set(state_dir, ask_id, LIVE, state="not needed")


def withdraw(state_dir: str, ask_id: str, story: str, why: str, by: str, at: str) -> Dict[str, Any]:
    """The ask of `story` taken back by its own story's session, kept as "withdrawn" with why, by and at. Raises
    ValueError for no waiting ask of that id and for an ask of another story, which stays."""
    why = _line("--why", why)

    def change(asks):
        found = asks.get(ask_id)
        if not found or _reads(state_dir, found)["state"] not in LIVE:
            raise ValueError(f"no ask {ask_id} waits")
        if found["story"] != story:
            raise ValueError(f"ask {ask_id} is of {found['story']}, not of {story}: only its own story's sessions close it; it stays")
        found.update(state="withdrawn", withdrawn={"why": why, "by": by, "at": at})
        return dict(found)
    return _edit(state_dir, change)


def take_tell(state_dir: str, ask_id: str) -> bool:
    """True for the one caller that takes the telling of a created ask not told yet: it is marked told, so a second sender
    (the check, while a send runs) finds it taken. told(state_dir, id, False) gives it back when the send failed."""
    def change(asks):
        found = asks.get(ask_id)
        if not found or found["state"] != "created" or found["told"]:
            return False
        found["told"] = True
        return True
    return _edit(state_dir, change)


def told(state_dir: str, ask_id: str, value: bool = True) -> Optional[Dict[str, Any]]:
    return _set(state_dir, ask_id, told=value)


def created(state_dir: str, chat_id: str, key: str) -> Optional[Dict[str, Any]]:
    """The ask of that chat gets state created and the new key; None when the chat is not one of an ask."""
    def change(asks):
        found = next((one for one in asks.values() if one["chat"] == chat_id and one["state"] == "chat"), None)
        if found:
            found.update(state="created", created=key)
        return found
    return _edit(state_dir, change)


def untold(state_dir: str) -> List[Dict[str, Any]]:
    """The created asks whose asking session has not heard the key."""
    return [one for one in _all(state_dir).values() if one["state"] == "created" and not one["told"]]


def seed(state_dir: str, chat_id: str, found: Dict[str, Any]) -> None:
    """The chat's draft as a subtask of the story, assigned to you, in the story's project; sprint stays empty. Only
    while the draft has not changed (version 0), and with no Changed line."""
    def put(one):
        if one["version"] == 0:
            one["fields"].update(type="Subtask", parent=found["story"], project=found["story"].rpartition("-")[0], assignee="me")
    draft.update(state_dir, chat_id, put)
