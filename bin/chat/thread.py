"""A chat's files, kept under <state_dir>/chats/<id>/ so a restart, the phone and a second tab show the same chat:
chat.json (its record), thread.jsonl (one message a line) and attach/<n>.<ext> (the files and texts of message n).
Everything is written through core/files, one writer at a time."""
import json
import os
import re
import sys
import uuid

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402

CHATS = "chats"
RECORD, THREAD, ATTACH = "chat.json", "thread.jsonl", "attach"
ENDED = "ended"
MAX_FILE = 8 << 20                                     # bytes of one file kept with a message


def folder(state_dir, chat_id):
    return os.path.join(state_dir, CHATS, chat_id)


def _path(state_dir, chat_id, name=RECORD):
    return os.path.join(folder(state_dir, chat_id), name)


def stamp(now):
    return now.strftime(clock.STAMP)


def get(state_dir, chat_id):
    """The chat's record, {} when there is none (an id that was never opened, or a name that is no id)."""
    return files.read_json(_path(state_dir, chat_id)) if re.fullmatch(r"[0-9a-f]{8}", str(chat_id)) else {}


def chats(state_dir):
    """Every chat's record, oldest first."""
    try:
        names = sorted(os.listdir(os.path.join(state_dir, CHATS)))
    except OSError:
        return []
    found = [get(state_dir, name) for name in names]
    return sorted((one for one in found if one), key=lambda one: one["at"])


def open_chat(state_dir, spec_name, args, now):
    """A new chat of the spec, with its record: no session yet."""
    chat = {"id": uuid.uuid4().hex[:8], "spec": spec_name, "args": dict(args), "session": "", "tmux": "",
            "state": "started", "hold": "", "at": stamp(now), "last": stamp(now), "model": "", "effort": ""}
    files.write_json(_path(state_dir, chat["id"]), chat)
    return chat


def find_open(state_dir, spec_name, args):
    """The chat of this spec and these args that is not ended, else None: a use has one at a time."""
    return next((one for one in chats(state_dir)
                 if one["spec"] == spec_name and one["args"] == dict(args) and one["state"] != ENDED), None)


def update(state_dir, chat_id, **fields):
    """The chat's record with `fields` changed, written; the record, {} for none."""
    with files.locked(_path(state_dir, chat_id)):
        chat = get(state_dir, chat_id)
        if chat:
            chat.update(fields)
            files.write_json(_path(state_dir, chat_id), chat)
        return chat


def see(state_dir, chat_id, n):
    """The chat's seen mark raised to message `n` (never past the last message, never lower), kept in its record;
    the record, {} for none."""
    with files.locked(_path(state_dir, chat_id)):
        chat = get(state_dir, chat_id)
        if chat:
            chat["seen"] = max(int(chat.get("seen") or 0), min(n, last_n(state_dir, chat_id)))
            files.write_json(_path(state_dir, chat_id), chat)
        return chat


def read(state_dir, chat_id, since=0):
    """The messages after number `since`, oldest first."""
    found = []
    try:
        with open(_path(state_dir, chat_id, THREAD), encoding="utf-8") as source:
            for line in source:
                try:
                    message = json.loads(line)
                except ValueError:
                    continue
                if isinstance(message, dict) and message.get("n", 0) > since:
                    found.append(message)
    except OSError:
        pass
    return found


def _write_all(state_dir, chat_id, messages):
    files.write_text(_path(state_dir, chat_id, THREAD), "".join(json.dumps(one) + "\n" for one in messages))


def add(state_dir, chat_id, who, kind, text, now, **fields):
    """One message at the thread's end (who: you, session or app); the chat's last time moves with it. A working line
    replaces the one before it: only the newest stays. Returns the message."""
    with files.locked(_path(state_dir, chat_id, THREAD)):
        every = read(state_dir, chat_id)
        message = {"n": max([one["n"] for one in every], default=0) + 1, "at": stamp(now), "who": who, "kind": kind,
                   "text": text, "fields": fields}
        if kind == "working":
            every = [one for one in every if one["kind"] != "working"]
        _write_all(state_dir, chat_id, every + [message])
    update(state_dir, chat_id, last=stamp(now))
    return message


def last_n(state_dir, chat_id):
    """The number of the thread's last message, 0 for none."""
    return max([one["n"] for one in read(state_dir, chat_id)], default=0)


def claim_undo(state_dir, chat_id, n):
    """The undo token of message `n`, taken: the message is marked undone in the same step, so a second press finds
    nothing. None when it has no token or was undone already."""
    with files.locked(_path(state_dir, chat_id, THREAD)):
        every = read(state_dir, chat_id)
        found = next((one for one in every if one["n"] == n), None)
        token = found and found["fields"].get("undo")
        if not token or found["fields"].get("undone"):
            return None
        found["fields"]["undone"] = True
        _write_all(state_dir, chat_id, every)
        return token


def mark(state_dir, chat_id, n, **fields):
    """The fields of message `n` changed (an Undo done, a send that arrived); the message, None for none."""
    with files.locked(_path(state_dir, chat_id, THREAD)):
        every = read(state_dir, chat_id)
        found = next((one for one in every if one["n"] == n), None)
        if found:
            found["fields"].update(fields)
            _write_all(state_dir, chat_id, every)
        return found


def attach(state_dir, chat_id, n, data, name):
    """Message `n`'s file `data` (bytes) kept as attach/<n>[-<k>].<ext> (the extension of `name`, letters and digits
    only); its path."""
    ext = re.sub(r"[^A-Za-z0-9]", "", os.path.splitext(name)[1])[:8] or "bin"
    base = os.path.join(folder(state_dir, chat_id), ATTACH)
    os.makedirs(base, exist_ok=True)
    path, count = os.path.join(base, f"{n}.{ext}"), 1
    while os.path.exists(path):
        count += 1
        path = os.path.join(base, f"{n}-{count}.{ext}")
    with open(path, "wb") as out:
        out.write(data)
    return path
