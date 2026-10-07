"""After an update, PR Watch's long-running processes run the new code, never a mix of old and new.

A process keeps the modules it loaded; after a swap its next lazy import reads the new files (a module the
release renamed was "No module named 'talkcarry'" two minutes after the update, 2026-10-07). So:

- the dashboard server: the update signals it once its swap is done (update.apply), and it restarts on the new code
  once the update has ended (dashboard/newcode.py: never on files still being replaced, nor in the middle of a
  re-apply that runs in it). A server on older code also restarts at its next request and at its own loop's turn.
- the review timer (`background.py timer`) runs nothing between its turns: before each one it starts again on new
  code (codeswap.turns).
"""
import json
import os
import signal
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402

RUN_FILE = ".dashboard.json"                           # <state_dir>/.dashboard.json: the dashboard that runs, its code
SIGNAL = signal.SIGUSR1                                # to the dashboard: the code on disk changed, restart on it


def after_update(state_dir, result, running):
    """update.apply's answer, passed on; once it says the code was swapped ("updated"), this install's dashboard server
    is told when it runs other code than running() now. Never this process: Update now runs in the server, which
    restarts once it answered."""
    if result.get("updated"):
        try:
            tell_dashboard(state_dir, running())
        except (OSError, RuntimeError):                # the code cannot be told: its own loop restarts it
            pass
    return result


def tell_dashboard(state_dir, code, repo=prwatch.REPO_DIR):
    """Signals the dashboard server the run file names when it is this install's (this copy's folder, and a server of
    this install that still runs: never a pid a crashed one left, which another program may have now) and runs other
    code than `code`. Returns its pid, or None when none was told."""
    info = run_file(os.path.join(state_dir, RUN_FILE))
    try:
        pid = int(info["pid"])
    except (ValueError, TypeError, KeyError):
        return None
    if info.get("repo") != repo or info.get("code") in (None, code) or pid == os.getpid() \
            or pid not in prwatch.dashboard_pids(state_dir):
        return None
    try:
        os.kill(pid, SIGNAL)
    except OSError:                                    # gone meanwhile: its successor starts on the new code
        return None
    return pid


def run_file(path):
    """The run file's {pid, url, port, token, repo, code}; {} when there is none or it does not read."""
    try:
        with open(path) as run:
            return json.load(run)
    except (OSError, ValueError):
        return {}
