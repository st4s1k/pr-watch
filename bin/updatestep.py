#!/usr/bin/env python3
"""The watcher's step 3 (bin/pr-watchd.py, its docstring says the whole step): a look for a new release when one is
due, then its announcement, or the automatic update. Its own module: the watcher's file only shrinks. The look and
the update are the updates feature's (bin/updates/); this step is the watcher's (its notify, log, marks and its
code-swap guard), and moves with the watcher's move-out."""
import json
import os
import subprocess
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import codeswap  # noqa: E402
import prwatch  # noqa: E402
import updatetop  # noqa: E402
from netpause import api as netpause  # noqa: E402
from updates import api as updates  # noqa: E402


def run(config, notify, append, mark, dry_run=False):
    """Step 3: a look for a new release when one is due (the full look every update_check_interval, a failed one
    again after 30 min; between two, the quick look every few minutes, which runs the full look at once when the
    release list changed), then the announcement of a new release, also of one the dashboard found when it started.
    Never raises. Shut down meanwhile: none (off: no updates); paused for the network (bin/netpause/): none, it
    waits for the pause's end. notify, append and mark: the watcher's (a notification, a log line, a mark)."""
    if (prwatch.off_state(config) or netpause.on(config["state_dir"])) and not dry_run:
        return
    try:
        quick = prwatch.release_look_due(config)
        if quick and not dry_run:
            mark(prwatch.LOOK_FILE, prwatch.clock().strftime(prwatch.STAMP))
        host = prwatch.HOST
        info = updates.check(host, updatetop, config, write=not dry_run) if updates.due(host, config) else \
            quick and updates.quick_check(host, updatetop, config, write=not dry_run)
        if info:
            if dry_run:
                print(f"UPDATE checked: {info.get('version')}, newest release {info.get('newVersion')}, behind "
                      f"{info.get('behind')}, ahead {info.get('ahead')}, error {info.get('error')}")
        else:
            info = updates.read_state(host, config)
            if dry_run:
                print("UPDATE not due (update_check_interval "
                      f"{config.get('update_check_interval')} s, last check {info.get('checkedAt')})")
            if not waiting(config, info):
                return
            info = updates.status(host, updatetop, config)   # the local part now: a pull by hand since then ends it
        if not waiting(config, info):
            return
        release = info["newVersion"]
        if config.get("auto_update"):                  # update.py auto sends the one notification, or says on the
            run_auto_update(config, dry_run)           # Update button why not now (tried again at the next look)
            return
        if info.get("notified") != release and not prwatch.after_hours(config):   # else when the hours start
            line = f"pr-watch update available: {release}"
            if dry_run:
                print(f"EVENT {line}")
            else:
                append("events.log", line)
                updates.remember(host, config, notified=release)
            notify(f"Update available: {release}", group="pr-watch-update",
                   subtitle="Open the dashboard to read what changed")
    except Exception as failure:                       # an update problem must never break the PR checks
        codeswap.end_if_swapped()
        if dry_run:
            print(f"UPDATE failed: {failure}")
        else:
            prwatch.report("updates", "error", f"Update check failed: {failure}", detail=traceback.format_exc(),
                           fix_hint="It is tried again at the next update check.", state_dir=config["state_dir"])


def waiting(config, info):
    """True when a look found a release newer than this copy that is not done with yet: with auto_update, not
    tried by the automatic update (one that waits is tried at each look); without, not notified."""
    release = info.get("newVersion")
    return bool(info.get("behind") and release) and \
        info.get("autoTried" if config.get("auto_update") else "notified") != release


def run_auto_update(config, dry_run):
    """update.py auto in its own session: reloading this LaunchAgent (a changed plist) stops this process,
    not the update. It says how it went itself (a notification, update.json, errors.log). One at a time: while
    another update installs (a waiting one whose job ended, bin/jobwait.py), this one leaves it to that one. A child
    that met the code swapped under it ends this check quietly (bin/codeswap.py); any other break reports the
    child's own last line."""
    if dry_run:
        print("UPDATE auto: would run update.py auto (same safe path as the Update button)")
        return
    if updates.installing_now(config):
        return
    out = err = ""
    child = None
    try:
        child = subprocess.Popen([sys.executable, os.path.join(HERE, "update.py"), "auto"], stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, text=True, start_new_session=True)
        out, err = child.communicate(timeout=300)
        json.loads(out.strip().splitlines()[-1])        # its answer; none when it broke
    except Exception as failure:                       # never break the PR checks
        codeswap.end_if_swapped()
        prwatch.report("updates", "error", f"Automatic update failed: {why_it_broke(failure, out, err, child)}",
                       detail=err or traceback.format_exc(),
                       fix_hint="Use Update on the dashboard: it says what stands in the way.",
                       state_dir=config["state_dir"])


def why_it_broke(failure, out, err, child):
    """The child's own words: its last stderr line; with none, its exit code when it printed no answer; else the
    failure that this step met (a timeout, an answer that is not JSON)."""
    lines = err.strip().splitlines()
    if lines:
        return lines[-1]
    if not out.strip() and child is not None and child.returncode is not None:
        return f"update.py auto printed no answer (exit code {child.returncode})"
    return str(failure)
