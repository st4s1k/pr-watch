"""tmux on pr-watch's own server (`tmux -L pr-watch`), started from your home folder: the one place PR Watch runs tmux.
Never the default server: a server pr-watch starts is the app's in macOS's eyes, so what your own tmux sessions on it
changed in an app was said to be PR Watch's ("prevented from modifying apps"); and its folder is never the app's. A
session an older version started on the default server (OLD_SERVER) is still found and closed. Its stand-in for
tests: fakes.Tmux, in place of run()."""
from __future__ import annotations

import os
import subprocess
import sys
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import tools  # noqa: E402

SERVER = "pr-watch"                                    # tmux -L: pr-watch's own server
OLD_SERVER = "default"                                 # where a version before SERVER started its sessions
GONE = "its window is gone"                            # ended()'s word for a session no server has
EXIT = "exited with status "                           # dead()'s words, then the status or the signal
SIGNAL = "was stopped by signal "


def run(*args: str, server: str = SERVER) -> subprocess.CompletedProcess:
    """One tmux call on `server` (-L always: in a pane, a bare call goes to the pane's $TMUX), from your home
    folder; exit 127 when tmux is not installed."""
    found = tools.find("tmux")
    if not found:
        return subprocess.CompletedProcess(args, 127, "", "tmux is not installed")
    return subprocess.run([found, "-L", server, *args], capture_output=True, text=True, timeout=30,
                          cwd=os.path.expanduser("~"))


def server_of(name: str) -> Optional[str]:
    """The server a session runs on: SERVER, OLD_SERVER (a version before SERVER started it there), else None."""
    for server in (SERVER, OLD_SERVER):
        if run("has-session", "-t", f"={name}", server=server).returncode == 0:
            return server
    return None


def dead(name: str, server: str = SERVER) -> Optional[str]:
    """How the command of a session ended (EXIT + status, SIGNAL + signal; its window stays while remain-on-exit is
    on), or None while it runs. On `server` only: ended() looks on every server."""
    found = run("display-message", "-p", "-t", f"={name}:", "#{pane_dead}|#{pane_dead_status}|#{pane_dead_signal}",
                server=server)
    flag, status, signal = (found.stdout.strip().split("|") + ["", "", ""])[:3]
    if found.returncode != 0 or flag != "1":
        return None
    return f"{EXIT}{status}" if status else f"{SIGNAL}{signal}" if signal else "ended"


def ended(name: str, server: Optional[str] = None) -> str:
    """"" while the session runs, else how it ended: dead()'s words, or GONE when no server has it. Looks on every
    server PR Watch uses (SERVER, OLD_SERVER); `server` is the one server_of() found, when the caller has it."""
    server = server or server_of(name)
    return (dead(name, server) or "") if server else GONE


def alive(name: str) -> bool:
    """True while the session's window is up and its command runs."""
    server = server_of(name)
    return server is not None and dead(name, server) is None


def kill(name: str) -> None:
    """Closes the session, also one an older version started on OLD_SERVER."""
    run("kill-session", "-t", f"={name}")
    if run("has-session", "-t", f"={name}", server=OLD_SERVER).returncode == 0:
        run("kill-session", "-t", f"={name}", server=OLD_SERVER)


def attach_command(name: str, server: str = SERVER) -> str:
    """What you type to open the session's window."""
    return f"tmux -L {server} attach -t {name}"
