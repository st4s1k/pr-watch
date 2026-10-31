"""The keys of the tickets PR Watch's New ticket chat created for you (created.json beside its drafts): My tickets' flow
never plans one by itself (autoplan.py). The chat writes a key when it creates a ticket (bin/newticket/create.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

FOLDER = "newticket"                                   # in the state folder: the drafts' folder (bin/newticket/draft.py)


def path(state_dir: str) -> str:
    return os.path.join(state_dir, FOLDER, "created.json")


def of(state_dir: str) -> set:
    """The keys of the tickets PR Watch created for you."""
    return set(files.read_json(path(state_dir)).get("keys") or [])


def remember(state_dir: str, key: str) -> None:
    with files.locked(path(state_dir)):
        files.write_json(path(state_dir), {"keys": sorted(of(state_dir) | {key})})
