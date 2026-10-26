"""What a PR Watch session does right now, said in a few words, read from its log by code and never asked of the model:
its open tool call (the newest one with no result yet) or its newest background run. A table, one row per kind of
call, like bin/guard/buildprocs.py; the first row that holds speaks. "running tests", "waits for a build slot", "pushing",
"rebasing", "editing notes.md", "reading the code". No row holds: no words, and the card keeps today's line.
Names no build tool: bin/guard/buildcommands.py and bin/guard/buildprocs.py know them.

Why: the maintainer, 2026-10-21, on a card while its fix session worked: "I don't see anything moving, is it doing
anything?"."""
from __future__ import annotations

import os
import re
import sys
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from guard.api import buildcommands  # noqa: E402
from guard.api import buildprocs  # noqa: E402
from devsession import nowhook  # noqa: E402

SPLIT = re.compile(r"&&|;|\||\n")                      # a command line is several commands
ENV = re.compile(r"^(?:\w+=\S*\s+)+")                     # variables set before a command: `A=1 tool args`
GIT = r"^git\b(?:\s+-C\s+\S+|\s+-c\s+\S+)*\s+"           # git, with or without a folder or a setting of its own


def parts(command: str) -> List[str]:
    """The commands of a command line, each without the variables set before it."""
    return [ENV.sub("", one.strip()) for one in SPLIT.split(command)]


def is_test(command: str) -> bool:
    """True when a part of `command` starts a build or a test run (a start of buildcommands.BUILDS, or a build of
    buildprocs)."""
    starts = [start for _, row in buildcommands.BUILDS for start in row]
    return any(buildprocs.is_build(part) or any(part == start or part.startswith(start + " ") for start in starts)
               for part in parts(command))


def _command(pattern: str):
    return lambda call: any(re.search(pattern, part) for part in parts(call.get("command") or ""))


# (the tools, a test of the call or None, its words: {name} is the file's name); the first row that holds speaks
ROWS = (
    (("Bash",), _command(r"\bbuildwait\.py\b"), "waits for a build slot"),
    (("Bash",), _command(GIT + r"push\b"), "pushing"),
    (("Bash",), _command(GIT + r"rebase\b"), "rebasing"),
    (("Bash",), lambda call: is_test(call.get("command") or ""), "running tests"),
    (("Edit", "Write", "MultiEdit", "NotebookEdit"), None, "editing {name}"),
    (("Read", "Grep", "Glob"), None, "reading the code"),
    (("Agent", "Task"), lambda call: bool(call.get("what")), "waiting for a helper: {what}"),
)
THINKING = "thinking"                                   # busy with no call and no run: the model is writing


def words_of(call: Dict[str, Any]) -> str:
    """The words of a call {tool, command, file, what, at}, "" when no row holds."""
    for tools, holds, words in ROWS:
        if call.get("tool") in tools and (holds is None or holds(call)):
            return words.format(name=os.path.basename(str(call.get("file") or "")) or "a file",
                                what=call.get("what") or "a task")
    return ""


def newest(call: Optional[Dict[str, Any]], going: List[Dict[str, Any]]) -> Optional[Tuple[str, str]]:
    """(words, since) of the newest of the open call and the runs ([{tool, command, since}], sessionlive.runs()) that have
    words; None when none has."""
    kinds = ([call] if call else []) + [{"tool": one["tool"], "command": one["command"], "what": one["what"], "at": one["since"]} for one in going]
    spoken = [(at, said, one["at"]) for one in kinds if (said := words_of(one)) and (at := nowhook.stamp(one["at"]))]
    if not spoken:
        return None
    _, said, since = max(spoken, key=lambda one: one[0])
    return said, since
