"""An update of the desktop app: it downloads the release's DMG and its .sha256, checks the SHA-256 and the signature
(whole, and by the same team when this app has a Developer ID), swaps the new app in for this one between two watcher
checks, and re-applies with the new app's code; a step that fails changes nothing and goes to errors.log (the
dashboard's Errors panel) with what to do. The app relaunches itself when it sees it was swapped."""
from __future__ import annotations

import glob
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import github, runlocks  # noqa: E402
from core.commands import outside  # noqa: E402
from core.host import Host  # noqa: E402
from core.installed import APP, APP_PART, REPO_DIR  # noqa: E402
from core.log import one_line  # noqa: E402
from updates import appreleases, hold, releasefiles, releases, state, swap  # noqa: E402
from updates.top import Top  # noqa: E402

# What to do about an app update that failed, by the step that failed (the Errors panel's fix hint)
APP_HINTS = {
    "download": "Nothing was changed. Check the network (and, for an Enterprise host, the gh login on the setup "
                "page), then press Update again; an automatic update tries again in 30 min.",
    "check": "Nothing was changed. The release's build may still be replacing its files: press Update again later "
             "(an automatic update tries again in 30 min). If it stays, do not install that DMG by hand: say so on "
             "the release page.",
    "copy": "Nothing was changed. Check the free disk space and that you can change {folder}, then press Update "
            "again.",
    "swap": "Nothing was changed: this app is as it was. Check that you can change {app} (Finder → Get Info → Sharing "
            "& Permissions), then press Update again.",
}
# What hdiutil says of a DMG it cannot open: after its SHA-256 matched, the release's file itself is broken ("check"),
# not the disk ("copy"). v1.152.2's said "attach failed - corrupt image" with 246 GB free.
BROKEN_DMG = re.compile(r"corrupt image|not recognized", re.I)


def download(asset: dict, release: str, folder: str) -> str:
    """One asset of a release into `folder`: with gh (it has the login), else from its address. Returns its path."""
    found = appreleases.app_upstream()
    if not found:
        raise RuntimeError(appreleases.NO_UPSTREAM)
    host, repo = found
    target = os.path.join(folder, asset["name"])
    try:
        github.gh_run(host, ["release", "download", release, "-R", f"{host}/{repo}", "-p", asset["name"],
                             "-D", folder, "--clobber"], timeout=900)
    except (OSError, RuntimeError, subprocess.SubprocessError) as failure:
        if not asset.get("url"):
            raise RuntimeError(f"could not download {asset['name']}: {failure}") from None
        releases.save_url(asset["url"], target)
    if not os.path.isfile(target):
        raise RuntimeError(f"could not download {asset['name']}")
    return target


def sweep(state_dir: str) -> None:
    """Removes every .update-* folder in the state folder (a download an update that stopped half way left). Only
    called under the update lock, so none is in use."""
    for left in glob.glob(os.path.join(state_dir, ".update-*")):
        shutil.rmtree(left, ignore_errors=True)


def team_of(app: str) -> Optional[str]:
    """The Developer ID team that signed an app, or None (signed ad hoc, or not at all)."""
    shown = outside(["codesign", "-dv", app], timeout=60).stderr
    found = re.search(r"^TeamIdentifier=(\S+)$", shown, re.M)
    return found.group(1) if found and found.group(1) != "not set" else None


def app_problem(app: str, release: str) -> Optional[str]:
    """Why the downloaded app may not replace this one, or None: its signature must be whole, by this app's team
    when this app has a Developer ID, and it must be the release it says."""
    verified = outside(["codesign", "--verify", "--deep", "--strict", app], timeout=300)
    if verified.returncode != 0:
        return f"its signature does not verify ({one_line(verified.stderr, 160)})"
    mine = team_of(APP or "")
    if mine and team_of(app) != mine:
        return f"it is not signed by this app's team ({mine})"
    inside = appreleases.read_file(os.path.join(app, APP_PART, "VERSION"))
    if inside != release:
        return f"it is {inside or 'no release'}, not {release}"
    return None


def install_app(host: Host, top: Top, config: dict, info: dict, how: str, jobs: str = "ask") -> dict:
    """apply() for the desktop app: downloads the newest release's DMG and .sha256, checks them, swaps the new app
    in for this one, and re-applies with the new app's code. Nothing is changed when a check fails; such a failure
    is "retry": the workflow may still be replacing the files (its signed build replaces bin/release.sh's). Each
    failure also goes to the Errors panel, with what to do about it (APP_HINTS); an automatic update's without a
    notification, as it is tried again by itself 30 min later (auto). `jobs`: as apply's, once the download's files
    are compared with these."""
    app = APP or ""
    release, span = info["newVersion"], f"{info['version']} -> {info['newVersion']}"
    entry = next(entry for entry in info["releases"] if entry["version"] == release)
    parent, name = os.path.split(app)

    def refused(why: str, step: str, detail: Optional[str] = None) -> dict:
        severity = "warning" if step == "download" else "error"     # a download may work by itself later
        host.report("updates", severity, f"Update to {release} not installed: {why}", detail=detail or why,
                    fix_hint=APP_HINTS[step].format(folder=parent, app=app), link=entry.get("url"),
                    state_dir=config["state_dir"], quiet=how == "auto-updated")
        return {"ok": False, "retry": True, "message": f"not updated: {why}"}

    fresh, old = (os.path.join(parent, f".{name[:-4]}.{kind}.app") for kind in ("new", "old"))
    work = tempfile.mkdtemp(prefix=".update-", dir=config["state_dir"])
    disk = os.path.join(work, "disk")
    attached, step = False, "download"
    try:
        dmg = download(entry["dmg"], release, work)
        wanted = (appreleases.read_file(download(entry["sha"], release, work)).split() or [""])[0].lower()
        with open(dmg, "rb") as source:
            if hashlib.sha256(source.read()).hexdigest() != wanted:
                return refused(f"the DMG of {release} does not match its SHA-256; nothing was changed", "check")
        step = "copy"
        os.makedirs(disk)
        opened = subprocess.run(["hdiutil", "attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", disk,
                                 dmg], capture_output=True, text=True, timeout=300)
        if opened.returncode and BROKEN_DMG.search(opened.stderr):
            return refused(f"the DMG of {release} will not open ({one_line(opened.stderr, 160)}); nothing was changed",
                           "check", detail=f"check: {opened.stderr.strip()}")
        opened.check_returncode()
        attached = True
        apps = sorted(item for item in os.listdir(disk) if item.endswith(".app"))
        if not apps:
            return refused(f"the DMG of {release} holds no app", "check")
        shutil.rmtree(fresh, ignore_errors=True)
        subprocess.run(["ditto", os.path.join(disk, apps[0]), fresh], capture_output=True, text=True, timeout=300,
                       check=True)
        problem = app_problem(fresh, release)
        if problem:
            return refused(f"the app in the DMG of {release}: {problem}; nothing was changed", "check")
        state.remember(host, config, touches={"release": release, "groups": releasefiles.groups(releasefiles.changed(
            REPO_DIR, os.path.join(fresh, APP_PART)))})
        answer = hold.hold(host, top, config, info, jobs)
        if answer:
            return answer
        step = "swap"
        with runlocks.held(config["state_dir"], runlocks.CHECK, runlocks.SWAP_WAIT) as between_checks:
            if not between_checks:
                return dict(swap.CHECK_RUNS)
            state.mark_installing(host, config, release, app=True)    # the swap starts: the page covers itself
            shutil.rmtree(old, ignore_errors=True)
            os.rename(app, old)
            try:
                os.rename(fresh, app)
            except OSError:
                os.rename(old, app)
                raise
    except (OSError, subprocess.SubprocessError, RuntimeError) as failure:
        why = one_line(getattr(failure, "stderr", None) or failure, 240)
        return refused(why, step, detail=f"{step}: {getattr(failure, 'stderr', None) or failure}")
    finally:
        if attached:
            try:
                subprocess.run(["hdiutil", "detach", "-force", disk], capture_output=True, timeout=120)
            except (OSError, subprocess.SubprocessError):
                pass                                   # a detach that fails or times out never skips the removal below
        shutil.rmtree(work, ignore_errors=True)
        shutil.rmtree(fresh, ignore_errors=True)
    # Re-apply with the code that just arrived, then the old app goes.
    result, steps = swap.reapplied("reapply-app", old)
    shutil.rmtree(old, ignore_errors=True)
    steps = ["downloaded, SHA-256 and signature checked", f"{name} swapped"] + steps
    ok = swap.settle(host, top, config, result, steps, span, f"{how} {span} (app): ")
    return {"ok": ok, "message": swap.finished(span, steps, ok), "steps": steps, "old": info["local"],
            "new": release, "from": info["version"], "to": release, "updated": True}
