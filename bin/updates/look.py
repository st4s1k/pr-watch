"""A look for a new release: what is known here without the network (local_state, status), the full look that
fetches (check: update.json, and the Errors panel when it fails or finds no release) and the quick look between two
(quick_check). An update is offered only for a release newer than the one this copy runs, and installs exactly that
release, never the branch head; a release GitHub marks as a pre-release is a beta, which an update takes only with
Beta updates on (releases.py). An update shows the release sections after the release this copy runs, up to the one
it installs (two releases behind: both); when there are none, the commit titles stand in."""
from __future__ import annotations

import os
import sys
from typing import Any, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, github  # noqa: E402
from core.host import Host  # noqa: E402
from core.installed import APP  # noqa: E402
from updates import appreleases, checkout, jobwords, releases, state  # noqa: E402
from updates.checkout import git, release_key  # noqa: E402
from updates.top import Top  # noqa: E402

MAX_TITLES = 10
ETAG_FILE = ".release-etag"                            # the release list's ETag at the last quick look (quick_check)
NO_RELEASE = "No release to update to yet"             # the Errors panel's record while the upstream branch has none


def fetch(config: dict) -> Any:
    """A look's network part. A checkout: fetch_tags, then the marks of its release tags (releases.tag_marks;
    None: not known now). The desktop app has no git: it reads the releases instead, and returns them."""
    if APP:
        return appreleases.app_releases()
    checkout.fetch_tags(config)
    return releases.tag_marks(release_place(config))


def running() -> str:
    """What this copy runs, to tell new code on disk: the commit, or the app's version."""
    return appreleases.app_version() if APP else git("rev-parse", "HEAD")


def local_state(host: Host, config: dict, found: Any = None) -> dict:
    """Everything that needs no network: the version here, the newest release on the upstream ref (as last
    fetched) that an update may take (releases.wanted, by the marks of this look's `found` or the last look's:
    `betas`, `fullReleases`), the commits and release sections between them, local changes. `behind` counts the
    commits up to that release, and only when it is newer than the release here. The desktop app: app_state."""
    if APP:
        return appreleases.app_state(host, config, found)
    marks = found if found is not None else state.read_state(host, config)
    betas, full = marks.get("betas") or [], marks.get("fullReleases")
    info = {"local": git("rev-parse", "HEAD"), "localDate": git("log", "-1", "--format=%cI", "HEAD"), "betas": betas,
            "fullReleases": full, "listRead": found is not None}
    info["localShort"] = info["local"][:7]
    info["version"], info["release"] = checkout.version("HEAD")
    info["dirty"] = [path for path in checkout.changed_files() if not path.startswith("skills/")]  # skills: kept
    current = checkout.changelog("HEAD")
    info["current"] = current[0] if current else None     # "What's new" for the running version
    try:
        info["ref"] = ref = checkout.fetched_ref(config)   # fetched at least once
    except RuntimeError as failure:
        info.update({"ref": None, "newVersion": None, "remote": None, "behind": 0, "ahead": 0, "commits": [],
                     "changes": [], "error": str(failure)})
        return info
    tags = checkout.releases(ref)
    newest = [tag for tag in tags if releases.wanted(tag, config, betas, full)]
    info["newVersion"], info["betasOnly"] = (newest[0] if newest else None), bool(tags) and not newest
    info["remote"] = git("rev-parse", f"{newest[0]}^{{commit}}") if newest else None
    newer = bool(newest) and (not info["release"] or release_key(newest[0]) > release_key(info["release"]))
    info["behind"] = int(git("rev-list", "--count", f"HEAD..{info['remote']}")) if newer else 0
    info["ahead"] = int(git("rev-list", "--count", f"{info['remote']}..HEAD")) if newer else 0
    log = git("log", f"--max-count={MAX_TITLES}", "--format=%h%x09%s", f"HEAD..{info['remote']}") if newer else ""
    info["commits"] = [dict(zip(("sha", "title"), line.split("\t", 1))) for line in log.splitlines() if "\t" in line]
    info["changes"] = checkout.new_entries(newest[0], info["release"]) if newer else []
    info["error"] = None
    return info


def release_place(config: dict) -> Optional[Tuple[str, str]]:
    """(host, "owner/repo") whose release list the quick look reads: the app's UPSTREAM, or the checkout's remote
    on GitHub (as git reaches it, or as configured: a url.<base>.insteadOf may send git elsewhere); None for a
    local folder."""
    if APP:
        return appreleases.app_upstream()
    try:
        remote = checkout.upstream(config)[0]
        for url in (git("remote", "get-url", remote, check=False), git("config", f"remote.{remote}.url", check=False)):
            if github.remote_address(url):
                return github.remote_address(url)
    except Exception:
        pass
    return None


def quick_check(host: Host, top: Top, config: dict, write: bool = True) -> Optional[dict]:
    """The quick look for a new release, every few minutes (the watcher, prwatch.release_look_due): one conditional
    request for the release list. Unchanged (304): None, nothing else. Changed, or the first look: the full look
    (check) at once, and its answer; one that fails is tried again after RETRY, as any. Neither answers: None (the
    full look's own schedule stays)."""
    found = release_place(config)
    if not found:
        return None
    path = os.path.join(config["state_dir"], ETAG_FILE)
    status_code, etag = releases.ask(*found, appreleases.read_file(path) or None)
    if status_code != 200:
        return None
    info = check(host, top, config, write=write)
    unread = info.get("listRead") is False and not info.get("error")   # a checkout's marks: asked again next time
    if write and etag and not unread:
        with open(path + ".tmp", "w") as out:
            out.write(etag + "\n")
        os.replace(path + ".tmp", path)
    return info


def check(host: Host, top: Top, config: dict, write: bool = True, seen: bool = False) -> dict:
    """Fetches, records the result in update.json and returns it. The watcher announces each new release once
    ("notified": the last one it did); `seen`: the person asked (Check for updates) and saw the answer, so a new
    release found now needs no notification."""
    info: dict
    try:
        info, failure, detail = local_state(host, config, fetch(config)), None, None
    except Exception as problem:
        info, failure, detail = {}, str(problem)[:240], str(problem)
    previous = state.read_state(host, config)      # read after the fetch: another look may have ended meanwhile
    if failure:                                    # offline, no access, no upstream: record, never raise
        info = dict(previous, error=failure)
    info["checkedAt"] = clock.now()
    # Each release is tried and notified once: keep the record, or a refusal would be retried (and notified) after
    # every check; a wait keeps its reason; a look while an update installs keeps its mark.
    for key in ("autoTried", "autoRetry", "autoResult", "autoWait", "notified", "installing", "touches"):
        if key in previous:
            info.setdefault(key, previous[key])
    if seen and info.get("behind"):
        info["notified"] = info.get("newVersion")
    if write:
        state.write_state(config, info)
        report_look(host, top, config, info, previous, detail)
    return info


def update_host(config: dict) -> Optional[str]:
    """The host updates come from (the app's releases, or the checkout's remote), or None (a local folder)."""
    if APP:
        found = appreleases.app_upstream()
        return found[0] if found else None
    try:
        found = github.remote_address(git("remote", "get-url", checkout.upstream(config)[0], check=False))
    except Exception:
        return None
    return found[0] if found else None


def report_look(host: Host, top: Top, config: dict, info: dict, previous: dict, detail: Optional[str] = None) -> None:
    """A look in the Errors panel (errors.log): a failed one, tried again in RETRY at most, marked recovered once a
    look works again; and a look that found no release on the upstream branch (this copy never updates then),
    marked recovered once one is there."""
    state_dir, place = config["state_dir"], update_host(config)
    if info.get("error"):
        if place and top.network_failure(info["error"], place, "update check", detail=detail, state_dir=state_dir):
            return                                     # one record with the repos that cannot reach that host either
        host.report("updates", "warning", f"Update check failed: {info['error']}", detail=detail or info["error"],
                    fix_hint="It is tried again in 30 min at most. Check for updates on the dashboard tries now.",
                    state_dir=state_dir)
        return
    if previous.get("error"):
        host.recovered("updates", f"Update check failed: {previous['error']}", state_dir=state_dir)
    if place:
        top.network_recovered(place, state_dir=state_dir)
    none = not info.get("newVersion") and not info.get("betasOnly")    # betas Beta updates skips are releases too
    if none and info.get("app"):                       # the desktop app follows releases with a DMG, no branch
        host.report("updates", "info", NO_RELEASE, detail=f"{info.get('ref')} has no release with its DMG yet.",
                    fix_hint="Nothing to do: Update offers the first release once its DMG is attached.",
                    state_dir=state_dir, recovers=True)
    elif none:
        host.report("updates", "info", NO_RELEASE, detail=f"{info.get('ref')} has no release tag (vX.Y.Z) yet.",
                    fix_hint="Nothing to do: Update offers the first release once it is out. If this copy should "
                             "follow another branch, set Update from branch in ⚙ Settings.",
                    state_dir=state_dir, recovers=True)
    elif "newVersion" in previous and not previous["newVersion"]:     # the last look found none
        host.recovered("updates", NO_RELEASE, state_dir=state_dir)


def status(host: Host, top: Top, config: dict) -> dict:
    """update.json as last written, its local part (a pull by hand shows at once) and the jobs a wait names as now."""
    saved = state.read_state(host, config)
    info: dict
    try:
        info = local_state(host, config)
    except Exception as failure:
        info = {"error": str(failure)[:240]}
    info["checkedAt"] = saved.get("checkedAt")
    if saved.get("error") and not info.get("error"):
        info["error"] = saved["error"]             # the last fetch failed: show why
    info["checkInterval"] = int(config.get("update_check_interval") or 0)
    info["autoUpdate"] = bool(config.get("auto_update"))
    info["showWhatsNew"] = config.get("update_show_whats_new") is not False   # What's new opens after an update
    info.update({key: saved.get(key) for key in ("autoResult", "autoTried", "notified")})
    wait = saved.get("autoWait") or {}             # why the release offered now did not install by itself
    shown = info["autoUpdate"] and info.get("behind") and not top.off(config)   # shut down: nothing tries
    info["autoWait"] = jobwords.live(top, config, wait) if shown and wait.get("release") == info.get("newVersion") else None
    info["installing"] = saved.get("installing") if state.installing_now(config) else None   # {version, app, at}
    return info
