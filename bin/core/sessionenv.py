"""A background session's environment, as tmux new-session's -e pairs: its tmux name (PR_WATCH_BACKGROUND: its hook and
pr-watch's scripts know the session by it), the config (only when it is not ~/.pr-watch: core/home.py), its PATH,
no __pycache__ written into the app, and gh opening no page in your browser (NO_PAGE: bin/guard/ghbrowser.py says why). Used by each review and pass: bin/background.py (a start, a
reopened session) and bin/threadreview.py (a new session that answers yours). outside(): the environment of a process
a session spawns (`pr-watch-ctl.sh repo` starts a ticket's session), without that session's marks."""
from __future__ import annotations

import sys
from typing import Dict, List, Mapping, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import dockerenv  # noqa: E402

NO_BYTECODE = "PYTHONDONTWRITEBYTECODE=1"              # the scripts a session runs write no __pycache__ into the app
DEFAULT_HOST = "github.com"                           # gh goes there with no GH_HOST
NO_PAGE = "GH_BROWSER=true"                            # gh opens a page with GH_BROWSER: `true` opens none
# what marks a process as run by a Claude Code session or in a tmux pane (Claude Code 2.1's names): never passed on
MARKS = ("CLAUDECODE", "CLAUDE_PID", "CLAUDE_EFFORT", "AI_AGENT", "CLAUDE_CODE_CHILD_SESSION", "CLAUDE_CODE_ENTRYPOINT",
         "CLAUDE_CODE_EXECPATH", "CLAUDE_CODE_MESSAGING_SOCKET", "CLAUDE_CODE_MESSAGING_TOKEN",
         "CLAUDE_CODE_SESSION_ATTENDED", "CLAUDE_CODE_SESSION_ID", "CLAUDE_CODE_SSE_PORT", "TMUX", "TMUX_PANE",
         "PR_WATCH_BACKGROUND")


def pairs(name: str, path: str, config_file: Optional[str], host: Optional[str] = None) -> List[str]:
    """The -e pairs of the session `name` with the PATH `path` (bin/background.py's pane_path()) and the config
    `config_file` (home.explicit(): None for ~/.pr-watch, which a session finds by itself). `host`: its repo's GitHub
    host; an Enterprise one is GH_HOST, so every bare `gh api repos/…` of the session goes there, not to github.com (gh's default)."""
    values = [f"PR_WATCH_BACKGROUND={name}", *([f"PR_WATCH_CONFIG={config_file}"] if config_file else []),
              f"PATH={path}", NO_BYTECODE, NO_PAGE]
    if host and host != DEFAULT_HOST:
        values.append(f"GH_HOST={host}")
    return [part for value in values for part in ("-e", value)]


def outside(environ: Mapping[str, str]) -> Dict[str, str]:
    """`environ` without MARKS, and with your Docker config back (dockerenv.restored). A start spawned from a session's
    command gives a tmux server it starts again its own environment: with the marks, every session on it would be that
    ended session's child; with the session's DOCKER_CONFIG, it would keep that state folder as your Docker config."""
    return dockerenv.restored({name: value for name, value in environ.items() if name not in MARKS})
