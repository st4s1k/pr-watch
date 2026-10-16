"""Where a word of a command points, and whether that is inside a session's own folders. `~`, $HOME and the variables
the session has (its environment, and those its command set before) are resolved; any other `$` is not: such a path
answers None, which the guard refuses for a write (the session writes the path out). A pattern (*, ?, […]) counts as
the folder it is in."""
from __future__ import annotations

import os
import re
import sys
from typing import Dict, Iterable, Optional, Sequence

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

VARIABLE = re.compile(r"\$(?:\{([A-Za-z_][A-Za-z0-9_]*)(?:(:?-)([^}]*))?\}|([A-Za-z_][A-Za-z0-9_]*))")
DEVICES = ("/dev/null", "/dev/stdout", "/dev/stderr", "/dev/tty")   # and /dev/fd/…: never a write to a file
PATTERN = re.compile(r"[*?\[]")
GUARD = "PR Watch's guard"                             # the start of each refusal the session reads


def resolve(word: str, cwd: Optional[str], names: Dict[str, str]) -> Optional[str]:
    """The absolute path `word` names from `cwd`; None when it cannot be known (a `$` left, or a relative path from a
    folder not known)."""
    word = expand(word, names)
    if "$" in word or "~" == word[:1]:
        return None
    pattern = PATTERN.search(word)
    if pattern:
        fixed = word[:pattern.start()]
        word = fixed if fixed.endswith("/") else os.path.dirname(fixed)
    if not os.path.isabs(word):
        if not cwd:
            return None
        word = os.path.join(cwd, word)
    return os.path.normpath(word)


def refusal(word: str, cwd: Optional[str], names: Dict[str, str], folders: Sequence[str]) -> str:
    """Why writing to `word` from `cwd` is refused: a place it cannot tell, or one outside `folders`."""
    path = resolve(word, cwd, names) if word else None
    if path is None:
        return f"{GUARD}: it cannot tell where {word or 'this file'} is. Write the path out in full."
    if not inside(path, folders):
        return f"{GUARD}: this session writes only in {', '.join(folders)}, not in {path}."
    return ""


def expand(word: str, names: Dict[str, str]) -> str:
    """`word` with `~` and the variables of `names` put in, ${A:-x} and ${A-x} as Bash reads them; an unknown one
    leaves a `$`, its default too (the session's shell may have it set)."""
    if word == "~" or word.startswith("~/"):
        word = names.get("HOME", "~") + word[1:]
    return VARIABLE.sub(lambda found: _value(found, names), word)


def _value(found, names):
    """What one $A, ${A}, ${A:-x} or ${A-x} stands for."""
    name, operator, default = found.group(1) or found.group(4), found.group(2), found.group(3)
    if name not in names:
        return "$"
    value = names[name]
    return expand(default, names) if operator == ":-" and not value else value


def inside(path: str, folders: Iterable[str]) -> bool:
    """`path` is one of `folders` or in one, links followed (a link in the worktree to elsewhere is elsewhere)."""
    if path in DEVICES or path.startswith("/dev/fd/"):
        return True
    real = os.path.realpath(path)
    for folder in folders:
        top = os.path.realpath(folder)
        if real == top or real.startswith(top.rstrip("/") + "/"):
            return True
    return False
