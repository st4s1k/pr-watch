"""A click on a choice of Claude Code's question dialog on a ticket's card (dialog.py), through api.py's POST
/api/tickets/choose: the keys that pick it go to the window of PR Watch's session (start.Acts' press), as a person's
would, while the dialog still asks that question. One press at a time per ticket (the dialog file's lock); one line
in actions.log."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import dialog, read, start, starts  # noqa: E402


def choose(host: Host, state_dir: str, acts: start.Acts, key: str, asked: dict) -> tuple:
    """A click on a choice of the dialog on ticket `key`'s card, asked {"id", "question": its n, "choice": its
    place}: (200, {"ok": True}) once the window took its keys, else (4xx, {"ok": False, "message": why})."""
    _, record = starts.holding(state_dir, key, read.story_of(state_dir, key))
    if not record or record.get("state") != "started":
        return 409, start.no(f"PR Watch's session is not on {key}")
    where = dialog.kept_path(state_dir, record["key"])
    with files.locked(where):
        opened = dialog.current(state_dir, record["key"], acts.dialog(record))
        if not opened or (opened["id"], opened["n"]) != (asked.get("id"), asked.get("question")):
            return 409, start.no("Its question in the window changed: look at it again")
        if opened["multi"]:
            return 409, start.no("It takes several choices: answer it in its window")
        choice = asked.get("choice")
        if not isinstance(choice, int) or isinstance(choice, bool) or not 0 <= choice < len(opened["choices"]):
            return 400, start.no("No such choice")
        if not acts.press(record, dialog.keys_of(choice, opened["of"] > 1 and opened["n"] == opened["of"] - 1)):
            return 409, start.no(f"Its window did not take the keys: {record.get('tmux')}")
        files.write_json(where, {"id": opened["id"], "answered": opened["n"] + 1})
    host.log(state_dir, f"{key}: your choice on My tickets went to PR Watch's session's window: "
                        f"{opened['choices'][choice]}")
    return 200, {"ok": True}
