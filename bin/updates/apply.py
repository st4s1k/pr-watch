"""Update: install the newest release, on one safe path for the Update button, Check for updates and the automatic
update. A git checkout fast-forwards to it, never further than the release and never anything but a fast-forward:
local changes to tracked files, or local commits that are not in the new release, make it refuse with the reason (a
checkout's edited skill files are kept and undone first: editedskills.py). The desktop app installs its DMG
(appinstall.py). Either then re-applies with the new code (swap.py).

    DRY_RUN=1            apply changes nothing: it says what it would do"""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import runlocks  # noqa: E402
from core.host import Host  # noqa: E402
from core.installed import APP, REPO_DIR  # noqa: E402
from core.log import one_line  # noqa: E402
from updates import appinstall, checkout, editedskills, hold, look, state, swap  # noqa: E402
from updates.top import Top  # noqa: E402

MARKS = ("betas", "fullReleases")                      # a checkout's marks of its release tags (releases.marks)


def apply(host: Host, top: Top, config: dict, how: str = "updated", jobs: str = "ask") -> dict:
    """Fast-forwards to the newest release and re-applies. Returns {ok, message, steps, old, new, updated}, old and
    new the commits, and after an update "from" and "to", the versions; "retry" with a failure that may pass by
    itself (a fetch, a download). `how` starts the actions.log line ("updated", or "auto-updated" for an
    automatic update). `jobs`: what to do when the release changes job files while jobs run (hold.hold())."""
    dry = os.environ.get("DRY_RUN") == "1"
    os.makedirs(config["state_dir"], exist_ok=True)
    with runlocks.held(config["state_dir"], runlocks.UPDATE) as mine:
        if not mine:
            return {"ok": False, "retry": True, "busy": True, "message": "an update is already running"}
        if not dry:                    # what an update that stopped half-way left: its mark (no cover before this one's
            state.unmark_installing(host, config)    # swap) and its download
            appinstall.sweep(config["state_dir"])
        try:
            info = look.local_state(host, config, look.fetch(config))
        except Exception as failure:
            return {"ok": False, "retry": True, "message": f"could not fetch the update: {failure}"}
        if info.get("error"):
            return {"ok": False, "message": info["error"]}
        if not dry:      # the app: this look's releases (one whose DMG went is no update now); a checkout: its marks
            state.remember(host, config, **(info if APP else {key: info[key] for key in MARKS}))
        release = info["newVersion"]
        if not release:
            none = f"already up to date at {info['version']}: newer versions are betas" if info.get("betasOnly") \
                else f"no release on {info['ref']} yet"
            return {"ok": True, "message": none, "steps": [], "old": info["local"], "new": info["local"], "updated": False}
        if info["dirty"]:
            shown = ", ".join(info["dirty"][:5]) + (" …" if len(info["dirty"]) > 5 else "")
            return {"ok": False, "message": f"not updated: local changes to tracked files ({shown}). "
                                            "Commit or revert them, then update."}
        if info["ahead"] and info["behind"]:
            return {"ok": False, "message": f"not updated: this copy and {release} have diverged "
                                            f"({info['ahead']} local commit(s) not in {release}). Only a fast-forward "
                                            "is safe; rebase or reset the local commits first."}
        if not info["behind"]:
            newest = "" if info["version"] == release else f" (the newest release is {release})"
            return {"ok": True, "message": f"already up to date at {info['version']}{newest}", "steps": [],
                    "old": info["local"], "new": info["local"], "updated": False}
        old, span = info["local"], f"{info['version']} -> {release}"
        if dry:
            what = "install" if APP else "fast-forward"
            return {"ok": True, "message": f"dry run: would {what} {span} ({info['behind']} "
                                           f"{'release' if APP else 'commit'}(s))",
                    "steps": [], "old": old, "new": old, "updated": False}
        answer = hold.hold(host, top, config, info, jobs)   # the app's files: compared once downloaded, if not yet
        if answer:
            return answer
        try:                                     # the page's cover goes up only at the swap (state.mark_installing)
            result = appinstall.install_app(host, top, config, info, how, jobs) if APP \
                else fast_forward(host, top, config, info, how)
        finally:
            state.unmark_installing(host, config)
        return top.after_update(config["state_dir"], result, look.running)   # swapped: the dashboard restarts


def fast_forward(host: Host, top: Top, config: dict, info: dict, how: str) -> dict:
    """apply() for a git checkout: fast-forwards to the newest release and re-applies with the new code."""
    old, new, release = info["local"], info["remote"], info["newVersion"]
    span = f"{info['version']} -> {release}"
    with runlocks.held(config["state_dir"], runlocks.CHECK, runlocks.SWAP_WAIT) as between_checks:
        if not between_checks:                     # never under a running check: it would import the new code
            return dict(swap.CHECK_RUNS)
        state.mark_installing(host, config, release, app=False)           # the swap starts: the page says so
        try:
            edited = sorted(set(checkout.changed_files("skills")) & set(
                checkout.git("diff", "--name-only", old, new, "--", "skills").splitlines()))
            kept = editedskills.keep_skill_edits(host, config, REPO_DIR, edited, revert=True)
        except (OSError, RuntimeError) as failure:
            return {"ok": False, "message": f"not updated: your edits to the skills could not be kept ({failure})"}
        try:
            checkout.git("merge", "--ff-only", "--quiet", new)
        except RuntimeError as failure:
            return {"ok": False, "message": f"not updated: {one_line(failure, 240)}"}
    result, steps = swap.reapplied("reapply", old, new)    # the new update.py knows what the new version needs
    steps = kept + steps
    ok = swap.settle(host, top, config, result, steps, span, f"{how} {span} ({old[:7]} -> {new[:7]}): ")
    return {"ok": ok, "message": swap.finished(span, steps, ok), "steps": steps, "old": old, "new": new,
            "from": info["version"], "to": release, "updated": True}
