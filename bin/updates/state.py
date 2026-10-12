"""What the updates remember: <state_dir>/update.json (the last look, the automatic update's tries, waits and
results, the mark of an update that installs), when the next look is due, and an update's line in actions.log."""
from __future__ import annotations

import os
import sys
from typing import Any

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, runlocks  # noqa: E402
from core.host import Host  # noqa: E402

RETRY = 1800                                           # a look that failed is tried again after this long at most


def path(config: dict) -> str:
    return os.path.join(config["state_dir"], "update.json")


def read_state(host: Host, config: dict) -> dict:
    """update.json as last written; {} before the first look. A broken one is kept aside and said in the Errors panel
    through the host (core/files.py's read_own)."""
    return files.read_own(path(config), host.report, state_dir=config["state_dir"])


def write_state(config: dict, data: dict) -> None:
    files.write_json(path(config), data)


def remember(host: Host, config: dict, **fields: Any) -> None:
    """These fields of update.json changed, the rest as it was."""
    write_state(config, dict(read_state(host, config), **fields))


def age(stamp: str) -> float:
    """Seconds since a clock.now() stamp, on the clock the tests can move (PR_WATCH_NOW); ValueError for one that
    does not read."""
    return (clock.clock() - clock.parse_stamp(stamp)).total_seconds()


def due(host: Host, config: dict) -> bool:
    """True when update_check_interval is on and the last look is older than it. A look that failed is tried
    again after RETRY at most: the look at login or at the dashboard's start often runs before the network is up."""
    every = int(config.get("update_check_interval") or 0)
    if every <= 0:
        return False
    saved = read_state(host, config)
    last = saved.get("checkedAt")
    if not last:
        return True
    if saved.get("error"):
        every = min(every, RETRY)
    return age(last) >= every


def mark_installing(host: Host, config: dict, release: str, app: bool) -> None:
    """The mark of an update that installs, {version, app, at}: the page covers itself with "Updating to vX" while it
    is there. Written right before the swap, once nothing can hold the release any more: a download, its checks or a
    wait for running jobs never cover the page."""
    remember(host, config, installing={"version": release, "app": bool(app), "at": clock.now()})


def unmark_installing(host: Host, config: dict) -> None:
    """The update ended, swapped or not: the mark goes."""
    saved = read_state(host, config)
    if "installing" in saved:
        write_state(config, {key: value for key, value in saved.items() if key != "installing"})


def installing_now(config: dict) -> bool:
    """True while an update runs (apply holds .update.lock): its "installing" mark is true only then, not one an
    update left that stopped half-way."""
    return runlocks.taken(config["state_dir"], runlocks.UPDATE)


def log_action(config: dict, line: str) -> None:
    """One line in actions.log, "<time> pr-watch <line>" (What's new finds the release an update came from in it)."""
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(os.path.join(config["state_dir"], "actions.log"), "a") as out:
        out.write(f"{clock.now()} pr-watch {' '.join(str(line).split())}\n")
