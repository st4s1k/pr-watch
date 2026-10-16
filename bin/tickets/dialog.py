"""Claude Code's own question dialog (its AskUserQuestion tool) open in the window of PR Watch's session on a ticket:
the card shows its question with each choice as a button, and a click answers it in the session's window, the choice
picked as a person would: Down to the choice, then Enter (keys_of(); dialogpick.py presses them). The dialog is read
from the session's transcript: a tool_use AskUserQuestion with no tool_result yet (open_in(); bin/ticketstart.py's
Acts.dialog reads the file). Once answered, its tool_result is in the transcript and the card has no dialog. A dialog of
several questions takes one click per question, in order: the ticket's folder keeps how many were clicked (FILE), and
the click on its last question presses Enter once more, on Claude Code's review of the answers, whose first choice
submits them. A question that takes several choices (multiSelect) shows its choices with no buttons: it is answered in
the window (Open terminal). A question answered in the window itself is not counted: the card then offers it until
the dialog's result, and a click there would pick a choice of its next question.

Why: the maintainer, 2026-10-16: "yes" to the terminal dialog on the card, so a question PR Watch's session asks in
its window is answered from the page, the Mac's or the phone's."""
from __future__ import annotations

import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from tickets import work  # noqa: E402

TOOL = "AskUserQuestion"                               # Claude Code's tool that opens the dialog
FILE = "dialog.json"                                   # {"id": the dialog's, "answered": its questions clicked}
TAIL = 512 * 1024                                      # bytes of a transcript read: an open dialog is at its end
DOWN, ENTER = "Down", "Enter"


def open_in(lines) -> dict | None:
    """{"id", "questions": [{"text", "header", "choices": [labels], "multi"}]} of the last AskUserQuestion of the
    transcript's `lines` with no tool_result yet, else None."""
    asked = {}
    for line in lines:
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        content = (entry.get("message") or {}).get("content") if isinstance(entry, dict) else None
        for part in content if isinstance(content, list) else []:
            if not isinstance(part, dict):
                continue
            if part.get("type") == "tool_use" and part.get("name") == TOOL:
                asked[part.get("id")] = part.get("input") or {}
            elif part.get("type") == "tool_result":
                asked.pop(part.get("tool_use_id"), None)
    if not asked:
        return None
    found, given = list(asked.items())[-1]
    questions = [{"text": str(one.get("question") or ""), "header": str(one.get("header") or ""),
                  "choices": [str(choice.get("label") if isinstance(choice, dict) else choice)
                              for choice in one.get("options") or []],
                  "multi": bool(one.get("multiSelect"))}
                 for one in given.get("questions") or [] if isinstance(one, dict)]
    return {"id": found, "questions": questions} if found and questions else None


def read_transcript(path: str | None) -> dict | None:
    """open_in() of the end of the transcript at `path`; None with no file."""
    if not path:
        return None
    try:
        with open(path, "rb") as source:
            source.seek(max(0, os.path.getsize(path) - TAIL))
            text = source.read().decode("utf-8", "replace")
    except OSError:
        return None
    return open_in(text.splitlines())


def kept_path(state_dir: str, key: str) -> str:
    return os.path.join(work.folder(state_dir, key), FILE)


def current(state_dir: str, key: str, found: dict | None) -> dict | None:
    """{"id", "n": the question to answer now, "of": how many, "text", "header", "choices", "multi"} of the dialog
    `found` (open_in()) in the window of the session on ticket `key`; None with none, or once each question was
    clicked (its answer is on its way)."""
    if not found:
        return None
    kept = files.read_json(kept_path(state_dir, key))
    at = (kept.get("answered") or 0) if kept.get("id") == found["id"] else 0
    if at >= len(found["questions"]):
        return None
    return {"id": found["id"], "n": at, "of": len(found["questions"]), **found["questions"][at]}


def keys_of(choice: int, submits: bool) -> list:
    """The keys that pick choice `choice` (0 the first) where the dialog's cursor starts on the first; submits: one
    more Enter on its review of the answers (the last question of several)."""
    return [DOWN] * choice + [ENTER] + ([ENTER] if submits else [])
