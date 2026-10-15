"""A new session's first prompt, kept off tmux's command line. tmux sends its whole command to its server as one
message and refuses one over about 16 KB ("command too long"), whatever the shell allows: on 2026-10-09 your session's
long message to the review started no session (nobody answered it), nor did a PR's long review prompt (no review
started all night). So the prompt goes in a file in the session's job folder (bin/jobfiles.py), and a shell in the
new window reads it, removes it and starts Claude Code with it as its first argument: the session gets the same first
message and the same flags as before, and tmux gets a command of a few hundred bytes."""
from __future__ import annotations

import contextlib
import os
import sys
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews import jobfiles  # noqa: E402

SHELL, FILE = "/bin/sh", "first-prompt.txt"
# $1 the file, $2 claude, then its flags. The file goes once read, and its folder when that leaves it empty: a review's
# keeps its scripts' link (jobfiles.link()), a session on code (bin/devhands.py, bin/ticketmine.py) has no other use.
READ = 'f=$1 c=$2; shift 2; p=$(cat "$f") || exit 1; rm -f "$f"; rmdir "${f%/*}" 2>/dev/null; exec "$c" "$p" "$@"'


def command(config: Dict[str, Any], session: str, claude: str, prompt: Optional[str]) -> List[str]:
    """What tmux new-session runs to start Claude Code session `session` with `prompt` as its first message: the
    shell that reads it from its file, then `claude`; the caller adds claude's flags after it. `claude` alone when
    there is no prompt. A new-session that fails leaves the file: a review's goes with its job folder
    (jobfiles.prune()), a session on code's with drop()."""
    if not prompt:
        return [claude]
    folder = jobfiles.home(config, session)
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, FILE)
    with open(path, "w", encoding="utf-8") as out:
        out.write(prompt)
    return [SHELL, "-c", READ, "first-prompt", path, claude]


def drop(config: Dict[str, Any], session: str) -> None:
    """The file of a session whose new-session failed, and its folder when that leaves it empty: the shell that
    removes them never ran. A session on code calls it: no prune() takes its job folder, which holds no link."""
    with contextlib.suppress(FileNotFoundError):
        os.remove(jobfiles.home(config, session, FILE))
    with contextlib.suppress(OSError):
        os.rmdir(jobfiles.home(config, session))
