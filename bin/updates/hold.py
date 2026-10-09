"""Whether a release found may install now. An update waits only when it changes what a running job uses
(releasefiles.py): the automatic update and Check for updates wait and say why (wait_auto: update.json's autoWait,
tried again by itself); Update asks first, then installs with the jobs ending on the old version (finish) or stopped
(stop). With auto-update on, Check for updates installs what it finds at once when that is safe (look_now)."""
from __future__ import annotations

import sys
from datetime import datetime, timedelta, timezone
from typing import List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from core.installed import APP  # noqa: E402
from updates import jobwords, look, releasefiles, state  # noqa: E402
from updates.checkout import git  # noqa: E402
from updates.top import Top  # noqa: E402


def look_now(host: Host, top: Top, config: dict, broken: Optional[str], write: bool = True) -> dict:
    """POST /api/update/check: a look now (check(), seen), and with auto_update on and a newer release whether the
    page installs it at once ("install": on Update's path) or why not now ("notNow": not_now(); `broken`: a config.json
    that does not parse, which the setup step after the swap reads). Returns {ok, message, install, notNow}."""
    info = look.check(host, top, config, write=write, seen=True)
    ok, release, later, install = not info.get("error"), info.get("newVersion"), None, False
    message = info.get("error") or (f"{release} is available" if info.get("behind")
                                    else "up to date" if release or info.get("betasOnly")
                                    else f"no release on {info.get('ref')} yet")
    if ok and info.get("behind") and config.get("auto_update"):
        running = [] if broken else in_the_way(host, top, config, info)
        later = f"{broken}: Undo last save first" if broken else jobwords.why(running) if running \
            else not_now(config, info)
        message = held_line(host, top, config, info["newVersion"], running) if running \
            else message + (f"; not installed now: {later}" if later else "; installing it now")
        install = not later
    return {"ok": ok, "message": message, "install": install, "notNow": later}


def not_now(config: dict, info: dict) -> Optional[str]:
    """Why a release that Check for updates found (auto_update on) cannot be installed at once, but for a running job
    (in_the_way()), or None: then the page installs it on the Update button's safe path. `info` is the check's."""
    if state.installing_now(config):
        return "an update is already running"                    # e.g. the watcher's automatic one
    if info.get("dirty"):
        return "this copy has local changes"
    if info.get("ahead"):
        return f"this copy and {info.get('newVersion')} have diverged"
    return None


def release_groups(host: Host, config: dict, info: dict) -> Optional[List[str]]:
    """What the newest release changes, ["jobs", "app"] or part of it (releasefiles.groups): a checkout's from git,
    the app's once its download was compared (appinstall: update.json's "touches"); None while not known."""
    if not APP:
        return releasefiles.groups(git("diff", "--name-only", info["local"], info["remote"]).splitlines())
    known = state.read_state(host, config).get("touches") or {}
    return known.get("groups") if known.get("release") == info.get("newVersion") else None


def in_the_way(host: Host, top: Top, config: dict, info: dict) -> List[dict]:
    """The running jobs that use what the newest release changes (Top.running_jobs): none while it changes no job
    file, or while that is not known yet."""
    groups = release_groups(host, config, info)
    return top.running_jobs(config) if groups and "jobs" in groups else []


def held_line(host: Host, top: Top, config: dict, release: str, running: List[dict]) -> str:
    """What a release that waits for running jobs says; with auto_update on, also on the Update button (autoWait)."""
    why = jobwords.why(running)
    if config.get("auto_update"):
        wait_auto(host, top, config, release, why, jobs=[jobwords.named(job) for job in running])
    return f"{release} found · not installed now: {why} · it installs when that ends, or press Update"


def hold(host: Host, top: Top, config: dict, info: dict, jobs: str) -> Optional[dict]:
    """apply()'s result when the release must not install now, else None. Only a release in_the_way() of jobs is held,
    by `jobs`: "wait" (the automatic update, Check for updates: tried again by itself), "ask" (Update: the page asks
    first, what it says in "ask"), "finish" (installs; the jobs end on this version's files, Top.keep_for_jobs),
    "stop" (stops the passes first, then as "finish")."""
    running = in_the_way(host, top, config, info)
    if running and jobs in ("finish", "stop"):
        try:
            if any(job["kept"] for job in (top.stop_jobs(config, running) if jobs == "stop" else running)):
                top.keep_for_jobs(config, info["version"])
        except OSError as failure:
            return {"ok": False, "message": f"not updated: the running jobs' files could not be kept ({failure})"}
    if not running or jobs in ("finish", "stop"):
        return None
    if jobs == "wait":
        return {"ok": False, "waits": True, "message": held_line(host, top, config, info["newVersion"], running)}
    return {"ok": False, "message": f"{info['newVersion']} not installed yet: {jobwords.why(running)}", "ask": {
        "release": info["newVersion"], "from": info["version"], "running": [jobwords.row(job) for job in running],
        "changes": [releasefiles.WORDS[name] for name in release_groups(host, config, info) or []]}}


def wait_auto(host: Host, top: Top, config: dict, release: str, why: str, after: Optional[float] = None,
              jobs: Optional[List[str]] = None) -> None:
    """An automatic update of `release` that does not install now and is tried again by itself: update.json's
    autoWait {release, why, at, next, jobs} (the Update button and its dialog say it; an older result is spent), and
    one actions.log line the first time per release and reason. `after`: seconds to the next try (default: the
    watcher's next look, Top.next_look); `jobs`: the running jobs it waits for, by name (jobwords.named): one that ended
    meanwhile tries again now (Top.job_ended)."""
    saved = state.read_state(host, config).get("autoWait") or {}
    if (saved.get("release"), saved.get("why")) != (release, why):
        state.log_action(config, f"auto-update of {release} not now: {why}")
    later = datetime.now(timezone.utc) + timedelta(seconds=after or top.next_look(config))
    state.remember(host, config, autoResult=None, autoWait={"release": release, "why": why, "at": clock.now(),
                                                            "jobs": jobs, "next": later.strftime(clock.STAMP)})
    top.job_ended(config)
