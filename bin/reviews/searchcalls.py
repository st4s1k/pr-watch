"""A grep, rg or find run in Bash, read as the Grep or Glob tool call it stands for, so the review's Activity tells it as
it told the tools (bin/reviews/actions.py). Claude Code 2.1.301 (its native build) has no Grep or Glob tool: a session
searches in Bash (bin/guard/searchreads.py)."""
from __future__ import annotations

import shlex
from typing import Dict, List, Optional, Tuple

SEARCHES = {"grep": "Grep", "rg": "Grep", "find": "Glob"}   # each command by the tool it stands for
TAKES_VALUE = {"-A", "-B", "-C", "-m", "-e", "-f", "-g", "-t", "-T", "--glob", "--type", "--include", "--exclude",
               "--regexp", "--max-count", "--context", "--after-context", "--before-context"}   # grep's and rg's
FIND_NAMES = ("-name", "-iname", "-path", "-ipath")    # find's tests of what a file is called


def bash_search(command: str) -> Optional[Tuple[str, Dict[str, str]]]:
    """(the tool, its input) a Bash grep, rg or find stands for: the Grep tool's pattern and path, or the Glob tool's
    (find's -name, its first folder); None for any other command."""
    try:
        words = shlex.split(command)
    except ValueError:                                 # an unclosed quote
        return None
    if not words or words[0] not in SEARCHES:
        return None
    if words[0] == "find":
        folders = [word for word in words[1:2] if not word.startswith(("-", "(", "!"))]
        named = next((value for test, value in zip(words, words[1:]) if test in FIND_NAMES), "")
        return "Glob", {"pattern": named, "path": folders[0] if folders else ""}
    given, plain, after = "", [], None  # type: str, List[str], Optional[str]
    for word in words[1:]:
        if after:
            given, after = (word if after in ("-e", "--regexp") else given), None
        elif word in TAKES_VALUE:
            after = word
        elif word.startswith("-"):
            continue
        else:
            plain.append(word)
    pattern = given or (plain.pop(0) if plain else "")
    return "Grep", {"pattern": pattern, "path": plain[0] if plain else ""}
