"""The swap and what comes after it. An update swaps the code only between two watcher checks: it holds the check's
lock while it swaps (core/runlocks.py), and gives up with CHECK_RUNS when a check still runs after SWAP_WAIT. Then the
code that just arrived re-applies what install.sh would change (bin/update.py reapply, or reapply-app for the desktop
app, run by its path: the new update.py knows what the new version needs), and the update has its line in
actions.log, its record when re-applying failed, and update.json's look again. An update is done only once the
watcher is loaded again (RELOAD_FAILED: reapply's step when it is not)."""
from __future__ import annotations

import json
import os
import subprocess
import sys
from typing import List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, runlocks  # noqa: E402
from core.host import Host  # noqa: E402
from core.installed import REPO_DIR  # noqa: E402
from updates import look, state  # noqa: E402
from updates.top import Top  # noqa: E402

CHECK_RUNS = {"ok": False, "retry": True,           # a swap's answer when a check still runs after runlocks.SWAP_WAIT
              "message": f"not updated: a PR check still ran after {runlocks.SWAP_WAIT / 60:g} min; nothing was changed"}
RELOAD_FAILED = "watcher reload FAILED: "
ENTRY = os.path.join(REPO_DIR, "bin", "update.py")     # the update's command line, run by its path


def reapplied(*args: str) -> Tuple[subprocess.CompletedProcess, List[str]]:
    """`update.py <args>` of the code on disk now (reapply <old> <new>, reapply-app <old app>): its finished process
    and its steps, or one step that says it failed."""
    result = subprocess.run([sys.executable, ENTRY, *args], capture_output=True, text=True, timeout=180,
                            env=dict(os.environ))
    try:
        return result, json.loads(result.stdout.strip().splitlines()[-1])["steps"]
    except (ValueError, IndexError, KeyError):
        return result, [f"re-apply failed: {(result.stderr or result.stdout).strip()[:200]}"]


def settle(host: Host, top: Top, config: dict, result: subprocess.CompletedProcess, steps: List[str],
           span: str, line: str) -> bool:
    """An update installed: `line` and its steps in actions.log; when re-applying worked, the refused steps may work
    now, else its record (unless the watcher could not be loaded again: reapply's critical record says it); and
    update.json's look of the new code. True when re-applying worked."""
    ok = result.returncode == 0
    state.log_action(config, line + "; ".join(steps))
    if ok:
        top.steps_may_work(config["state_dir"])          # the refused steps may be on the lists now
    elif not unfinished(steps):                          # a watcher not loaded again: reapply's critical record
        host.report("updates", "error", f"Updated {span}, but re-applying it failed",
                    detail="\n".join(steps + [result.stderr.strip()]), state_dir=config["state_dir"],
                    fix_hint="⚙ Settings → Re-run setup → Install applies it again.")
    state.write_state(config, dict(state.read_state(host, config), **look.local_state(host, config),
                                   checkedAt=clock.now()))
    return ok


def finished(span: str, steps: List[str], ok: bool) -> str:
    """The message of an update that was installed: done, or what it did not finish."""
    if ok:
        return f"updated {span}"
    why = unfinished(steps)
    return f"updated {span}, but it did not finish: " + (
        f"the watcher could not be loaded again ({why}). Press Power on; if it fails again: ⚙ Settings → Re-run "
        "setup → Install" if why else "re-applying it failed. ⚙ Settings → Re-run setup → Install applies it again")


def unfinished(steps: List[str]) -> Optional[str]:
    """What keeps an update from being done, from reapply's steps: the watcher it could not load again, or None."""
    return next((step[len(RELOAD_FAILED):] for step in steps if step.startswith(RELOAD_FAILED)), None)
