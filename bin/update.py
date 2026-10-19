#!/usr/bin/env python3
"""Updates for this repo: find a new release on its upstream branch, fast-forward to it, re-apply.

The command line of the updates feature: what it does is bin/updates/ (its README.md), run here with the app's host
and its top (bin/updatetop.py); the re-apply after an update is bin/reapply.py. Run by its path (bin/release.sh,
bin/build-app.sh, bin/pr-watch-ctl.sh, the watcher's update step, an update in flight: an older install runs the new
release's reapply and reapply-app), so its path and its command line stay.

A release is a tag vX.Y.Z on the upstream branch (bin/release.sh cuts one). An update is offered only for a
release newer than the one this copy runs, and installs exactly that release, never the branch head. The desktop
app follows the same releases on GitHub instead (its VERSION and UPSTREAM files), and installs a release's DMG once
its SHA-256 and signature are checked.

Usage:
    update.py status                 what is known now (local git only, no network), as JSON
    update.py check                  fetch the upstream branch and its release tags, write
                                     <state_dir>/update.json, print it (a failed fetch, or no release on the
                                     upstream branch, also goes to errors.log, the dashboard's Errors panel)
    update.py quick-check            the watcher's quick look every 5 min: one conditional request (If-None-Match,
                                     the last answer's ETag) for the release list; unchanged (a 304, not counted
                                     against the API limit): prints null; changed: runs `check` and prints it
    update.py apply                  fetch, fast-forward only to the newest release, then run `reapply` from
                                     the NEW code
    update.py reapply <old> <new>    re-apply what install.sh would change between two commits:
                                     Desktop app (rebuilt when it changed), LaunchAgent (only if its plist
                                     changed, or a pause from before is Manual now), the installed
                                     skills merged with the new release (bin/skillsync.py)
    update.py reapply-app <old app>  the same after the desktop app was swapped (run by the new app's code;
                                     <old app> is the one it replaced): LaunchAgent, the installed skills (ones
                                     still linked into the app copied out, with the edits made in the old app)
    update.py changelog [<commit>]   the CHANGELOG.md sections of a commit (default HEAD), as JSON
    update.py cut <vX.Y.Z> [--dry-run]   bin/release.sh's changelog step: checks that the version is newer
                                     than every release tag here and that CHANGELOG.md starts with a
                                     "## Unreleased" section that says something, turns that heading into
                                     "## vX.Y.Z · <today>" (not with --dry-run) and prints the section: the
                                     release notes
    update.py summary                one line for `pr-watch-ctl.sh status`
    update.py prw                    bin/prw (PR Watch's commands in Rust) made current: built with cargo, else the
                                     release's prebuilt, its SHA-256 checked (install.sh); exit 1 with why
    update.py place <git remote url>  host/owner/repo of a GitHub remote (bin/release.sh and bin/build-app.sh
                                     write it into the app as its UPSTREAM); exit 1 for a local folder
    update.py auto                   automatic update (config "auto_update": true), started by the watcher once a check
                                     found a new release, and at once when a job it waited for ends (bin/jobwait.py):
                                     the same safe path as the Update button, once per release, never while a job here
                                     uses what it changes; one notification with what changed, or with why it was
                                     refused (a fetch or a download that fails, or a DMG that fails its checks, is tried
                                     again 30 min later, with no notification)

    DRY_RUN=1            apply changes nothing: it says what it would do
    PR_WATCH_APPLY_DRY=1 apply fast-forwards git, but only reports the app / LaunchAgent / skills steps
                         (used by the tests, so a test never touches the real LaunchAgent)
    PR_WATCH_LOCAL_REMOTES_ONLY=1   fetch only from a remote that is a local folder, and read only file://
                         addresses (the test sandbox)
    PR_WATCH_RELEASES_API   the address of the release list when gh cannot read it (default: GitHub's API;
                         the tests use a file:// one)
    PR_WATCH_REVIEW_PATTERN   a review runs by hand while a process's command line starts with this (the tests;
                         bin/jobfiles.py: what a running job uses)

The upstream branch is config "update_branch" ("main" = <remote>/main, or "origin/main"); empty means the current
branch's upstream. Only a fast-forward is ever done: local changes to tracked files, or local commits that are not in
the new release, make `apply` refuse with the reason. Changes to skill files are the exception: the ones the release
changes are kept in <state_dir>/skill-edits/<time>/ and undone first; the others stay as they are.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
import reapply  # noqa: E402
import skillsync  # noqa: E402
import updatetop  # noqa: E402
from updates import api as updates  # noqa: E402


def summary(info):
    """status() in one line for `pr-watch-ctl.sh status`, or None before anything is known."""
    if not info.get("version"):
        return None
    line = f"Version: {info['version']}"
    if info.get("behind"):
        line += f", update available: {info['newVersion']} (update on the dashboard)"
    elif info.get("checkedAt") and info.get("ref") and not info.get("newVersion") and not info.get("betasOnly"):
        line += f", no release on {info['ref']} yet (last looked {info['checkedAt']})"
    elif info.get("checkedAt"):
        line += f", up to date (last looked {info['checkedAt']})"
    return line


def reapplied(steps):
    """reapply's answer, printed for the update that ran it; exit 1 when the watcher could not be loaded again."""
    print(json.dumps({"steps": steps}))
    sys.exit(1 if updates.unfinished(steps) else 0)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    action, given = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None
    if action == "changelog":
        print(json.dumps(updates.changelog("HEAD" if given is None else given), indent=1))
        return
    if action == "cut":                                # bin/release.sh, also where no config.json is
        try:
            print(updates.cut_release(given or "", write="--dry-run" not in sys.argv), end="")
        except ValueError as failure:
            sys.exit(str(failure))
        return
    if action == "prw":                                # install.sh, also with no config
        try:
            print(updates.get_prw(prwatch.REPO_DIR))
        except RuntimeError as failure:
            sys.exit(str(failure))
        return
    if action == "place":                              # bin/release.sh and bin/build-app.sh, also with no config
        found = updates.upstream_of(given or "")
        if not found:
            sys.exit(1)
        print("/".join(found))
        return
    config, host, write = prwatch.load(), prwatch.HOST, os.environ.get("DRY_RUN") != "1"
    if action == "status":
        print(json.dumps(updates.status(host, updatetop, config), indent=1))
    elif action == "check":
        print(json.dumps(updates.check(host, updatetop, config, write=write), indent=1))
    elif action == "quick-check":
        print(json.dumps(updates.quick_check(host, updatetop, config, write=write), indent=1))
    elif action == "apply":
        result = updates.apply(host, updatetop, config)
        print(json.dumps(result, indent=1))
        sys.exit(0 if result.get("ok") else 1)
    elif action == "reapply":
        old, new = sys.argv[2], sys.argv[3]
        reapplied(reapply.reapply(config, updates.skill_names(old), updates.skill_names(new), commits=(old, new)))
    elif action == "reapply-app":
        old = os.path.join(sys.argv[2], prwatch.APP_PART)
        reapplied(reapply.reapply(config, skillsync.names(old), skillsync.names(prwatch.REPO_DIR), sources=(old,)))
    elif action == "auto":
        print(json.dumps(updates.auto(host, updatetop, config)))
    elif action == "summary":                          # one line for `pr-watch-ctl.sh status`
        line = summary(updates.status(host, updatetop, config))
        if line:
            print(line)
    else:
        sys.exit(f"unknown action {action}")


if __name__ == "__main__":
    main()
