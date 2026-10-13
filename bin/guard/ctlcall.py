"""PR Watch's own command, pr-watch-ctl.sh, run only with the words a session was given (its limits' ctl_words: the
own fixer's are pr-fix's, bin/fixtools.py). Its permission list holds only those words, but an allow rule in your
settings still adds to it (setup's "Add them for me" allows the command with every word); the guard holds whatever
the settings say. A session given no words (the one on a ticket) runs every word."""
from __future__ import annotations

import os
import sys
from typing import Sequence

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard import paths  # noqa: E402

GUARD = paths.GUARD
CTL = "pr-watch-ctl.sh"


def refusal(words: Sequence[str], allowed: Sequence[str]) -> str:
    """Why the command `words` may not run: pr-watch-ctl.sh with a word not in `allowed`; "" for any other command,
    or when `allowed` names none."""
    if not allowed or not words or os.path.basename(words[0]) != CTL:
        return ""
    word = words[1] if len(words) > 1 else ""
    if word in allowed:
        return ""
    return (f"{GUARD}: this session runs {CTL} only with {', '.join(allowed)}, not "
            f"{f'with {word}' if word else 'alone'}.")
