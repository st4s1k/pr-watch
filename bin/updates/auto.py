"""The automatic update (config "auto_update": true): started by the watcher once a look found a new release
(bin/update.py auto), and at once when a job it waited for ends (bin/jobwait.py retry). The same safe path as the
Update button, once per release, never while a job here uses what it changes; one notification with what changed,
or with why it was refused (a fetch or a download that fails, or a DMG that fails its checks, is tried again 30 min
later, with no notification)."""
from __future__ import annotations

import os
import re
import sys
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.files import locked  # noqa: E402
from core.host import Host  # noqa: E402
from core.installed import APP  # noqa: E402
from updates import appreleases, checkout, hold, look, state  # noqa: E402
from updates.apply import apply  # noqa: E402
from updates.top import Top  # noqa: E402

NOT_READY = "its download is not on the release yet"   # listed at the look, its DMG gone by the install
TRIES = 3                                              # a try that met another update's lock waits for it, then again


def first_change(commit: str = "HEAD") -> str:
    """The first bullet of the newest changelog section (in a release, of its first change), without its
    Added/Changed/Fixed tag. The desktop app has no git: its own CHANGELOG.md, the new one after a swap."""
    entries = appreleases.own_changelog() if APP else checkout.changelog(commit)
    if not entries:
        return ""
    lines = entries[0]["lines"] + [line for part in entries[0]["parts"] for line in part["lines"]]
    if not lines:
        return entries[0]["title"]
    line = re.sub(r"^\s*[-*]\s+", "", lines[0])
    return re.sub(r"^\*\*(Added|Changed|Fixed|Removed|Security)\*\*\s*", "", line).replace("`", "")


def auto(host: Host, top: Top, config: dict) -> dict:
    """One automatic update attempt. Returns {"action": "none"|"deferred"|"busy"|"updated"|"unfinished"|"refused",
    "message"}. Tries each release once: a refusal (local changes, diverged) is not retried until a newer release,
    and the Update button stays, with the reason. "deferred": not now, tried again by itself, with no notification:
    a running job uses what it changes (hold.hold()), or a failure that may pass by itself (a fetch, the app's download
    or its checks; again after RETRY), its reason in autoWait (hold.wait_auto); or its DMG went after the look (no
    update until a look finds it whole). "busy": another update (Update on the dashboard) holds the lock: it
    installs, and says how it went; nothing is recorded or sent here."""
    if not config.get("auto_update"):
        return {"action": "none", "message": "auto_update is off"}
    try:
        info = look.local_state(host, config)
    except Exception as failure:
        return {"action": "none", "message": str(failure)[:200]}
    if info.get("error") or not info.get("behind"):
        return {"action": "none", "message": info.get("error") or "up to date"}
    release, saved = info["newVersion"], state.read_state(host, config)
    if saved.get("autoTried") == release:
        return {"action": "none", "message": f"already tried {release}"}
    later = saved.get("autoRetry") or {}
    if later.get("release") == release and state.age(later["at"]) < state.RETRY:
        return {"action": "deferred", "message": f"{release} is tried again {state.RETRY // 60} min after the last try"}
    result = apply(host, top, config, how="auto-updated", jobs="wait")
    if result.get("busy") or result.get("waits"):          # waits: a job uses what it changes (autoWait says it)
        return {"action": "busy" if result.get("busy") else "deferred", "message": result["message"]}
    done = bool(result.get("ok") and result.get("updated"))
    title = config.get("title") or "PR watch"
    if done:
        release = result["to"]                             # the newest release now, maybe newer than the look's
        text = f"PR watch updated to {release}: {first_change('HEAD')}"[:220]
        message = text
    elif result.get("updated"):                            # installed, not finished: its record says why, and
        release = result["to"]                             # notifies (no second notification here)
        message = f"Updated to {release}, but it did not finish: see Errors"
        state.log_action(config, f"auto-update not finished: {result['message']}")
        state.remember(host, config, autoTried=release, notified=release, autoWait=None,
                       autoResult={"ok": False, "message": message, "at": clock.now()})
        return {"action": "unfinished", "message": message}
    elif result.get("ok"):
        if not APP or appreleases.app_version() == release or os.environ.get("DRY_RUN") == "1":   # nothing to do
            return {"action": "none", "message": result.get("message")}               # after all (updated by hand)
        # Listed at the look, its DMG gone by the install (being replaced): no update now (apply kept its look), so
        # nothing is offered or said on the page; the look that finds it whole tries again.
        state.log_action(config, f"auto-update of {release} not now: {NOT_READY}")
        state.remember(host, config, autoWait=None)
        return {"action": "deferred", "message": f"{release}: {NOT_READY}; trying again at the next look"}
    elif result.get("retry"):                              # e.g. the workflow still replaces the DMG: again later
        reason = result.get("message", "").replace("not updated: ", "")
        hold.wait_auto(host, top, config, release, reason, after=state.RETRY)
        state.remember(host, config, autoRetry={"release": release, "at": clock.now()})
        return {"action": "deferred",
                "message": f"Update not installed yet: {reason}; trying again in {state.RETRY // 60} min"[:220]}
    else:
        reason = result.get("message", "refused").replace("not updated: ", "")
        text = f"Update not installed: {reason}"[:220]
        message = text
        state.log_action(config, f"auto-update refused: {reason}")
        host.report("updates", "warning", f"Automatic update not installed: {reason}", state_dir=config["state_dir"],
                    fix_hint="Open Update on the dashboard: it says what to fix first.")
    state.remember(host, config, autoTried=release, notified=release, autoWait=None,
                   autoResult={"ok": done, "message": message, "at": clock.now()})
    if not os.environ.get("DRY_RUN") == "1" and not top.after_hours(config):   # at night: the dialog says it
        top.notify(dict(config, title=title), text, group="pr-watch-update",
                   subtitle=None if done else "Use Update on the dashboard")
    return {"action": "updated" if done else "refused", "message": message}


def retry(host: Host, top: Top, config: dict) -> dict:
    """auto() now, one try at a time (bin/jobwait.py retry, started where a job the wait named ended). One that met
    another update's lock (the watcher's look, which may only decide to wait on what ran before) waits until that
    update is done, then tries again. One with nothing to do (up to date: Update was pressed meanwhile; auto-update
    off) drops the wait, or each job's end would try again for nothing. Returns auto()'s answer."""
    answer = {"action": "busy", "message": "an update is already running"}   # each try met another's lock
    with locked(os.path.join(config["state_dir"], ".jobwait")):
        for _ in range(TRIES):
            answer = auto(host, top, config)
            if answer["action"] != "busy":
                break
            while state.installing_now(config):
                time.sleep(1)
        if answer["action"] == "none":
            state.remember(host, config, autoWait=None)
    return answer
