#!/usr/bin/env python3
"""Updates for this repo: find a new release on its upstream branch, fast-forward to it, re-apply.

A release is a tag vX.Y.Z on the upstream branch (bin/release.sh cuts one). An update is offered only for a
release newer than the one this copy runs, and installs exactly that release, never the branch head.

The desktop app (this copy sits in PR Watch.app/Contents/Resources/pr-watch, with no git) follows the same
releases on GitHub instead: its VERSION file is its version, its UPSTREAM file (host/owner/repo) where they
are. A look reads the releases with gh (github.com also answers without a login); an update downloads the
release's DMG and its .sha256, checks the SHA-256 and the signature (whole, and by the same team when this app
has a Developer ID), swaps the new app in for this one, and re-applies with the new app's code; a step that
fails changes nothing and goes to errors.log (the dashboard's Errors panel) with what to do. The app relaunches
itself when it sees it was swapped. A release is an update only once both files are attached.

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
    update.py place <git remote url>  host/owner/repo of a GitHub remote (bin/release.sh and bin/build-app.sh
                                     write it into the app as its UPSTREAM); exit 1 for a local folder
    update.py auto                   automatic update (config "auto_update": true), started by the watcher
                                     once a check found a new release: the same safe path as the Update
                                     button, once per release, never while a job here uses what it changes; one
                                     notification with what changed, or with why it was refused (a fetch or
                                     a download that fails, or a DMG that fails its checks, is tried again
                                     30 min later, with no notification)

The version of a copy: its release tag when HEAD is one ("v1.2.0"); after a release, that tag and how many
commits HEAD is past it ("v1.2.0+3", e.g. a checkout of main); with no release in its history, the short commit.

CHANGELOG.md: the changes since the last release sit on top under "## Unreleased", one "### <title>" each with
its bullets; bin/release.sh turns that heading into "## vX.Y.Z · YYYY-MM-DD". The sections from before
releases, "## <date> · [<short sha> · ]<title>" with bullets, stay as they are. An update shows the release
sections after the release this copy runs, up to the one it installs (two releases behind: both); when there
are none, the commit titles stand in.

    DRY_RUN=1            apply changes nothing: it says what it would do
    PR_WATCH_APPLY_DRY=1 apply fast-forwards git, but only reports the app / LaunchAgent / skills steps
                         (used by the tests, so a test never touches the real LaunchAgent)
    PR_WATCH_LOCAL_REMOTES_ONLY=1   fetch only from a remote that is a local folder, and read only file://
                         addresses (the test sandbox)
    PR_WATCH_RELEASES_API   the address of the release list when gh cannot read it (default: GitHub's API;
                         the tests use a file:// one)
    PR_WATCH_REVIEW_PATTERN   a review runs by hand while a process's command line starts with this (the tests;
                         bin/jobfiles.py: what a running job uses)

The upstream branch is config "update_branch" ("main" = <remote>/main, or "origin/main"); empty means the
current branch's upstream. Only a fast-forward is ever done: local changes to tracked files, or local
commits that are not in the new release, make `apply` refuse with the reason. Changes to skill files are the
exception: the ones the release changes are kept in <state_dir>/skill-edits/<time>/ and undone first; the others
stay as they are.
"""
import fcntl
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from datetime import date, datetime, timedelta, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import jobfiles  # noqa: E402
from notes import cut, sections  # noqa: E402  (CHANGELOG.md's text)
import prwatch  # noqa: E402
import skillsync  # noqa: E402

REPO_DIR = prwatch.REPO_DIR
APP = prwatch.APP                                      # the desktop app this copy sits in, or None
MAX_TITLES = 10
RETRY = 1800                                           # a look that failed is tried again after this long at most
NOT_READY = "its download is not on the release yet"   # listed at the look, its DMG gone by the install
ETAG_FILE = ".release-etag"                            # the release list's ETag at the last quick look (quick_check)
RELEASE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")


def now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def git(*args, timeout=60, check=True, strip=True):
    env = dict(os.environ, GIT_TERMINAL_PROMPT="0", GIT_SSH_COMMAND="ssh -o BatchMode=yes -o LogLevel=ERROR")
    result = subprocess.run(["git", "-C", REPO_DIR, *args], capture_output=True, text=True, timeout=timeout, env=env)
    if check and result.returncode != 0:
        raise RuntimeError(f"git {args[0]}: {(result.stderr or result.stdout).strip()[:240]}")
    return result.stdout.strip() if strip else result.stdout


def upstream(config):
    """(remote, branch, ref) to update from, e.g. ("origin", "main", "origin/main")."""
    remotes = git("remote").split()
    wanted = (config.get("update_branch") or "").strip()
    if not wanted:
        try:
            wanted = git("rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}")
        except RuntimeError:
            raise RuntimeError("the current branch has no upstream; set update_branch (e.g. main)")
    head, _, rest = wanted.partition("/")
    if rest and head in remotes:
        return head, rest, wanted
    try:
        current = git("rev-parse", "--abbrev-ref", "HEAD")
        remote = git("config", f"branch.{current}.remote", check=False) or "origin"
    except RuntimeError:
        remote = "origin"
    return remote, wanted, f"{remote}/{wanted}"


def fetch(config):
    """Fetches the upstream branch and the release tags (a release tag moved upstream moves here too). An https
    remote falls back to gh as the credential helper. One fetch at a time: two at once (the dashboard's look at
    its start and a click on Check for updates) fail to lock the ref, so a second one waits for the first.
    The desktop app has no git: it reads the releases instead, and returns them."""
    if APP:
        return app_releases()
    remote, branch, _ = upstream(config)
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1":
        url = git("remote", "get-url", remote, check=False)
        if not (url.startswith("/") or url.startswith("file://")):
            raise RuntimeError(f"fetch skipped: {remote} is not a local folder (test sandbox)")
    refs = [f"+refs/heads/{branch}:refs/remotes/{remote}/{branch}", "+refs/tags/v*:refs/tags/v*"]
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(os.path.join(config["state_dir"], ".fetch.lock"), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            git("fetch", "--quiet", "--no-tags", remote, *refs)
            return
        except (RuntimeError, subprocess.TimeoutExpired) as first:
            url = git("remote", "get-url", remote, check=False)
            if not url.startswith("https://"):
                raise RuntimeError(f"fetch failed: {first}") from None
        git("-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential", "fetch", "--quiet",
            "--no-tags", remote, *refs)


def changelog(commit="HEAD"):
    """The CHANGELOG.md sections of a commit, newest first: [{version, date, sha, title, lines, parts}]. A release
    ("## v1.2.0 · 2026-10-01") has its version as title and its changes in parts, [{title, lines}] from each
    "### <title>"; "## Unreleased" the same, with no version or date. A section from before releases has its
    date, sha (or None) and title, and its bullets in lines."""
    return sections(git("show", f"{commit}:CHANGELOG.md", check=False))


def release_key(tag):
    return tuple(int(number) for number in RELEASE.match(tag).groups())


def releases(commit=None):
    """The release tags (vX.Y.Z) in a commit's history (None: all of them here), newest first."""
    listed = git("tag", "--list", "v*", *(["--merged", commit] if commit else []))
    return sorted((tag for tag in listed.split() if RELEASE.match(tag)), key=release_key, reverse=True)


def version(commit="HEAD"):
    """(the version shown for a commit, the release it is or comes after): ("v1.2.0", "v1.2.0"), three commits
    later ("v1.2.0+3", "v1.2.0"), with no release in its history ("1a2b3c4", None)."""
    tags = releases(commit)
    if not tags:
        return git("rev-parse", commit)[:7], None
    after = int(git("rev-list", "--count", f"{tags[0]}..{commit}"))
    return (f"{tags[0]}+{after}" if after else tags[0]), tags[0]


def new_entries(release, since):
    """The release sections an update to `release` brings: those in its CHANGELOG.md after the release `since`
    (None: every one), up to and with `release`."""
    low, high = release_key(since) if since else (), release_key(release)
    return [entry for entry in changelog(release) if entry["version"] and low < release_key(entry["version"]) <= high]


def whats_new(since):
    """What's new after an update: the CHANGELOG.md sections of the running version newer than the release `since`
    ("v1.2.0", or a checkout's "v1.2.0+3"), newest first, up to and with the running one (a checkout's
    "Unreleased" on top too); at most 30 of them. A `since` that names no release: only the running one's."""
    if APP:
        entries, here = sections(read_file(os.path.join(REPO_DIR, "CHANGELOG.md"))), app_version()
    else:
        entries, here = changelog("HEAD"), version("HEAD")[1] or ""
    seen = re.match(r"^(v\d+\.\d+\.\d+)", since or "")
    high = release_key(here) if RELEASE.match(here) else None
    if not seen:                                       # the running one's, as "current" in local_state
        return ([entry for entry in entries if entry["version"] == here] if APP else [])[:1] or entries[:1]
    low = release_key(seen.group(1))

    def brought(entry):
        if not entry["version"]:
            return entry["title"] == "Unreleased" and not APP
        return low < release_key(entry["version"]) and (high is None or release_key(entry["version"]) <= high)
    return [entry for entry in entries if brought(entry)][:30]


# ---------- the desktop app: releases on GitHub instead of git ----------

LOGIN = "gh is not logged in to {host}, where the app's updates are: press Log in next to it on the setup page"


def read_file(path):
    try:
        with open(path) as source:
            return source.read().strip()
    except OSError:
        return ""


def place(url):
    """(host, "owner/repo") of a git remote's address: git@host:owner/repo.git, https://host/owner/repo(.git) or
    ssh://git@host[:port]/owner/repo.git. None for a local folder, or anything else."""
    found = re.match(r"^[a-z+]+://(?:[^@/]+@)?([^/:]+)(?::\d+)?/(.+)$", url or "") \
        or re.match(r"^(?:[^@/]+@)?([^/:]+):(?!/)(.+)$", url or "")
    if not found:
        return None
    host, repo = found.group(1), re.sub(r"\.git$", "", found.group(2).strip("/"))
    return (host, repo) if repo.count("/") == 1 else None


def app_version():
    """The desktop app's version: its VERSION file, which bin/build-app.sh wrote."""
    return read_file(os.path.join(REPO_DIR, "VERSION")) or "unknown"


def app_upstream():
    """(host, "owner/repo") of the app's releases, from the UPSTREAM file bin/build-app.sh wrote, or None."""
    host, _, repo = read_file(os.path.join(REPO_DIR, "UPSTREAM")).partition("/")
    return (host, repo) if host and repo.count("/") == 1 else None


def read_url(url, target=None):
    """What an https (or file://, in the tests) address answers; saved to `target` when given."""
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1" and not url.startswith("file://"):
        raise RuntimeError(f"not read: {url} is not a local file (test sandbox)")
    with urllib.request.urlopen(url, timeout=120) as answer:
        if not target:
            return answer.read()
        with open(target, "wb") as out:
            shutil.copyfileobj(answer, out)
    return None


def app_releases():
    """The app's releases (vX.Y.Z; no draft or pre-release) that have their DMG and its .sha256 attached, newest
    first: [{version, date, notes, url, dmg, sha}], dmg and sha those assets {name, url}. A release without both
    is no update yet: released with bin/release.sh --no-dmg until the workflow attaches them, or while it replaces
    them. gh reads them when it is logged in to the host; github.com also answers without a login (a public repo),
    an Enterprise host does not."""
    found = app_upstream()
    if not found:
        raise RuntimeError("this app does not say where its releases are (no UPSTREAM file in it)")
    host, repo = found
    path = f"repos/{repo}/releases?per_page=30"
    try:
        listed = prwatch.gh(host, "api", path, timeout=60)
    except Exception as failure:
        if host != "github.com":
            if isinstance(failure, OSError) or prwatch.failure_kind(failure) == "auth":
                raise RuntimeError(LOGIN.format(host=host)) from None
            raise RuntimeError(f"could not read the releases of {host}/{repo}: {prwatch.one_line(failure, 200)}") \
                from None
        listed = json.loads(read_url(os.environ.get("PR_WATCH_RELEASES_API") or f"https://api.github.com/{path}"))
    releases = []
    for entry in listed or []:
        tag = entry.get("tag_name") or ""
        if entry.get("draft") or entry.get("prerelease") or not RELEASE.match(tag):
            continue
        assets = {asset["name"]: {"name": asset["name"], "url": asset.get("browser_download_url")}
                  for asset in entry.get("assets") or []}
        dmg = next((asset for name, asset in sorted(assets.items()) if name.endswith(".dmg")), None)
        sha = dmg and assets.get(dmg["name"] + ".sha256")
        if not sha:
            continue
        releases.append({"version": tag, "date": (entry.get("published_at") or "")[:10], "notes": entry.get("body") or "",
                         "url": entry.get("html_url"), "dmg": dmg, "sha": sha})
    return sorted(releases, key=lambda release: release_key(release["version"]), reverse=True)


def app_state(config, found=None):
    """local_state of the desktop app: its version is the VERSION file, the releases are this look's (`found`) or
    the last look's. `behind` counts the releases newer than this one; `changes` are their notes."""
    here = app_version()
    release = here if RELEASE.match(here) else None
    entries = sections(read_file(os.path.join(REPO_DIR, "CHANGELOG.md")))
    current = next((entry for entry in entries if entry["version"] == here), entries[0] if entries else None)
    listed = found if found is not None else read_state(config).get("releases") or []
    newer = [entry for entry in listed if not release or release_key(entry["version"]) > release_key(release)]
    place = app_upstream()
    return {"app": True, "local": here, "localShort": here, "version": here, "release": release,
            "localDate": current and current["date"], "dirty": [], "current": current,
            "ref": "/".join(place) if place else None, "releases": listed,
            "newVersion": listed[0]["version"] if listed else None, "remote": listed[0]["version"] if listed else None,
            "behind": len(newer), "ahead": 0, "commits": [],
            "changes": [sections(f"## {entry['version']} · {entry['date'] or '0000-00-00'}\n{entry['notes']}")[0]
                        for entry in newer],
            "releaseUrl": newer[0]["url"] if newer else None,
            "error": None if place else "this app does not say where its releases are (no UPSTREAM file in it)"}


def download(asset, release, folder):
    """One asset of a release into `folder`: with gh (it has the login), else from its address. Returns its path."""
    host, repo = app_upstream()
    target = os.path.join(folder, asset["name"])
    try:
        prwatch.gh_run(host, ["release", "download", release, "-R", f"{host}/{repo}", "-p", asset["name"],
                              "-D", folder, "--clobber"], timeout=900)
    except (OSError, RuntimeError, subprocess.SubprocessError) as failure:
        if not asset.get("url"):
            raise RuntimeError(f"could not download {asset['name']}: {failure}") from None
        read_url(asset["url"], target)
    if not os.path.isfile(target):
        raise RuntimeError(f"could not download {asset['name']}")
    return target


def team_of(app):
    """The Developer ID team that signed an app, or None (signed ad hoc, or not at all)."""
    shown = prwatch.outside(["codesign", "-dv", app], timeout=60).stderr
    found = re.search(r"^TeamIdentifier=(\S+)$", shown, re.M)
    return found.group(1) if found and found.group(1) != "not set" else None


def app_problem(app, release):
    """Why the downloaded app may not replace this one, or None: its signature must be whole, by this app's team
    when this app has a Developer ID, and it must be the release it says."""
    verified = prwatch.outside(["codesign", "--verify", "--deep", "--strict", app], timeout=300)
    if verified.returncode != 0:
        return f"its signature does not verify ({prwatch.one_line(verified.stderr, 160)})"
    mine = team_of(APP)
    if mine and team_of(app) != mine:
        return f"it is not signed by this app's team ({mine})"
    inside = read_file(os.path.join(app, prwatch.APP_PART, "VERSION"))
    if inside != release:
        return f"it is {inside or 'no release'}, not {release}"
    return None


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


def install_app(config, info, how, jobs="ask"):
    """apply() for the desktop app: downloads the newest release's DMG and .sha256, checks them, swaps the new app
    in for this one, and re-applies with the new app's code. Nothing is changed when a check fails; such a failure
    is "retry": the workflow may still be replacing the files (its signed build replaces bin/release.sh's). Each
    failure also goes to the Errors panel, with what to do about it (APP_HINTS); an automatic update's without a
    notification, as it is tried again by itself 30 min later (auto). `jobs`: as apply's, once the download's files
    are compared with these."""
    release, span = info["newVersion"], f"{info['version']} -> {info['newVersion']}"
    entry = next(entry for entry in info["releases"] if entry["version"] == release)
    parent, name = os.path.split(APP)

    def refused(why, step, detail=None):
        severity = "warning" if step == "download" else "error"     # a download may work by itself later
        prwatch.report("updates", severity, f"Update to {release} not installed: {why}", detail=detail or why,
                       fix_hint=APP_HINTS[step].format(folder=parent, app=APP), link=entry.get("url"),
                       state_dir=config["state_dir"], quiet=how == "auto-updated")
        return {"ok": False, "retry": True, "message": f"not updated: {why}"}

    fresh, old = (os.path.join(parent, f".{name[:-4]}.{kind}.app") for kind in ("new", "old"))
    work = tempfile.mkdtemp(prefix=".update-", dir=config["state_dir"])
    disk = os.path.join(work, "disk")
    attached, step = False, "download"
    try:
        dmg = download(entry["dmg"], release, work)
        wanted = (read_file(download(entry["sha"], release, work)).split() or [""])[0].lower()
        with open(dmg, "rb") as source:
            if hashlib.sha256(source.read()).hexdigest() != wanted:
                return refused(f"the DMG of {release} does not match its SHA-256; nothing was changed", "check")
        step = "copy"
        os.makedirs(disk)
        subprocess.run(["hdiutil", "attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", disk, dmg],
                       capture_output=True, text=True, timeout=300, check=True)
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
        remember(config, touches={"release": release, "groups": jobfiles.groups(jobfiles.changed(
            REPO_DIR, os.path.join(fresh, prwatch.APP_PART)))})
        answer = hold(config, info, jobs)
        if answer:
            return answer
        step = "swap"
        shutil.rmtree(old, ignore_errors=True)
        os.rename(APP, old)
        try:
            os.rename(fresh, APP)
        except OSError:
            os.rename(old, APP)
            raise
    except (OSError, subprocess.SubprocessError, RuntimeError) as failure:
        why = prwatch.one_line(getattr(failure, "stderr", None) or failure, 240)
        return refused(why, step, detail=f"{step}: {getattr(failure, 'stderr', None) or failure}")
    finally:
        if attached:
            subprocess.run(["hdiutil", "detach", "-force", disk], capture_output=True, timeout=120)
        shutil.rmtree(work, ignore_errors=True)
        shutil.rmtree(fresh, ignore_errors=True)
    # Re-apply with the code that just arrived, then the old app goes.
    result = subprocess.run([sys.executable, os.path.join(HERE, "update.py"), "reapply-app", old],
                            capture_output=True, text=True, timeout=180, env=dict(os.environ))
    try:
        steps = json.loads(result.stdout.strip().splitlines()[-1])["steps"]
    except (ValueError, IndexError, KeyError):
        steps = [f"re-apply failed: {(result.stderr or result.stdout).strip()[:200]}"]
    shutil.rmtree(old, ignore_errors=True)
    steps = ["downloaded, SHA-256 and signature checked", f"{name} swapped"] + steps
    ok = result.returncode == 0
    log_action(config, f"{how} {span} (app): " + "; ".join(steps))
    if ok:
        steps_may_work(config)
    elif not unfinished(steps):                          # a watcher not loaded again: reapply's critical record
        prwatch.report("updates", "error", f"Updated {span}, but re-applying it failed",
                       detail="\n".join(steps + [result.stderr.strip()]), state_dir=config["state_dir"],
                       fix_hint="⚙ Settings → Re-run setup → Install applies it again.")
    write_state(config, dict(read_state(config), **local_state(config), checkedAt=now()))
    return {"ok": ok, "message": finished(span, steps, ok), "steps": steps, "old": info["local"],
            "new": release, "from": info["version"], "to": release, "updated": True}


def running():
    """What this copy runs, to tell new code on disk: the commit, or the app's version."""
    return app_version() if APP else git("rev-parse", "HEAD")


def local_state(config, found=None):
    """Everything that needs no network: the version here, the newest release on the upstream ref (as last
    fetched), the commits and release sections between them, local changes. `behind` counts the commits up to
    the newest release, and only when it is newer than the release here. The desktop app: app_state."""
    if APP:
        return app_state(config, found)
    info = {"local": git("rev-parse", "HEAD"), "localDate": git("log", "-1", "--format=%cI", "HEAD")}
    info["localShort"] = info["local"][:7]
    info["version"], info["release"] = version("HEAD")
    info["dirty"] = [path for path in changed_files() if not path.startswith("skills/")]  # skills: kept, not refused
    current = changelog("HEAD")
    info["current"] = current[0] if current else None     # "What's new" for the running version
    try:
        _, _, ref = upstream(config)
        info["ref"] = ref
        git("rev-parse", "--verify", f"{ref}^{{commit}}")   # fetched at least once
    except RuntimeError as failure:
        info.update({"ref": None, "newVersion": None, "remote": None, "behind": 0, "ahead": 0, "commits": [],
                     "changes": [], "error": str(failure)})
        return info
    newest = releases(ref)
    info["newVersion"] = newest[0] if newest else None
    info["remote"] = git("rev-parse", f"{newest[0]}^{{commit}}") if newest else None
    newer = bool(newest) and (not info["release"] or release_key(newest[0]) > release_key(info["release"]))
    info["behind"] = int(git("rev-list", "--count", f"HEAD..{info['remote']}")) if newer else 0
    info["ahead"] = int(git("rev-list", "--count", f"{info['remote']}..HEAD")) if newer else 0
    log = git("log", f"--max-count={MAX_TITLES}", "--format=%h%x09%s", f"HEAD..{info['remote']}") if newer else ""
    info["commits"] = [dict(zip(("sha", "title"), line.split("\t", 1))) for line in log.splitlines() if "\t" in line]
    info["changes"] = new_entries(newest[0], info["release"]) if newer else []
    info["error"] = None
    return info


def state_file(config):
    return os.path.join(config["state_dir"], "update.json")


def read_state(config):
    return prwatch.read_state(state_file(config), state_dir=config["state_dir"])


def write_state(config, data):
    prwatch.write_json(state_file(config), data)


def remember(config, **fields):
    write_state(config, dict(read_state(config), **fields))


def age(stamp):
    """Seconds since a now() stamp, on the clock the tests can move (PR_WATCH_NOW)."""
    then = datetime.strptime(stamp, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
    return (prwatch.clock() - then).total_seconds()


def due(config):
    """True when update_check_interval is on and the last look is older than it. A look that failed is tried
    again after RETRY at most: the look at login or at the dashboard's start often runs before the network is up."""
    every = int(config.get("update_check_interval") or 0)
    if every <= 0:
        return False
    saved = read_state(config)
    last = saved.get("checkedAt")
    if not last:
        return True
    if saved.get("error"):
        every = min(every, RETRY)
    return age(last) >= every


def release_place(config):
    """(host, "owner/repo") whose release list the quick look reads: the app's UPSTREAM, or the checkout's remote
    on GitHub (as git reaches it, or as configured: a url.<base>.insteadOf may send git elsewhere); None for a
    local folder."""
    if APP:
        return app_upstream()
    try:
        remote = upstream(config)[0]
        for url in (git("remote", "get-url", remote, check=False), git("config", f"remote.{remote}.url", check=False)):
            if prwatch.remote_address(url):
                return prwatch.remote_address(url)
    except Exception:
        pass
    return None


def ask_releases(host, repo, etag):
    """One conditional request for the release list (If-None-Match): (status, ETag). 304: unchanged since `etag`;
    a tiny answer that does not count against the API limit (with a login; without, github.com counts it). gh when
    it answers; on github.com without a login the address (a file:// one in the tests has no ETag: the list's hash
    stands in). (None, None) when neither answers:
    no tries again, the next quick look is minutes away."""
    path = f"repos/{repo}/releases?per_page=30"
    try:
        result = subprocess.run(["gh", "api", "-i", path, *(["-H", f"If-None-Match: {etag}"] if etag else [])],
                                capture_output=True, text=True, env=prwatch.gh_env(host), timeout=30)
        head = result.stdout.replace("\r\n", "\n").partition("\n\n")[0]
        status = re.match(r"^HTTP/\S+ (200|304)\b", head)           # gh exits 1 on a 304, its head printed
        if status:
            found = re.search(r"(?im)^etag:\s*(.+?)\s*$", head)
            return int(status.group(1)), found.group(1) if found else etag
    except (OSError, subprocess.TimeoutExpired):
        pass
    if host != "github.com":
        return None, None
    url = os.environ.get("PR_WATCH_RELEASES_API") or f"https://api.github.com/{path}"
    try:
        if url.startswith("file://"):
            found = "sha256:" + hashlib.sha256(read_url(url)).hexdigest()
            return (304 if found == etag else 200), found
        if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1":
            return None, None
        request = urllib.request.Request(url, headers={"If-None-Match": etag} if etag else {})
        with urllib.request.urlopen(request, timeout=30) as answer:
            return answer.status, answer.headers.get("ETag")
    except urllib.error.HTTPError as answer:
        return (304, etag) if answer.code == 304 else (None, None)
    except Exception:
        return None, None


def quick_check(config, write=True):
    """The quick look for a new release, every few minutes (the watcher, prwatch.release_look_due): one conditional
    request for the release list. Unchanged (304): None, nothing else. Changed, or the first look: the full look
    (check) at once, and its answer; one that fails is tried again after RETRY, as any. Neither answers: None (the
    full look's own schedule stays)."""
    found = release_place(config)
    if not found:
        return None
    path = os.path.join(config["state_dir"], ETAG_FILE)
    status, etag = ask_releases(*found, read_file(path) or None)
    if status != 200:
        return None
    info = check(config, write=write)
    if write and etag:
        with open(path + ".tmp", "w") as out:
            out.write(etag + "\n")
        os.replace(path + ".tmp", path)
    return info


def check(config, write=True, seen=False):
    """Fetches, records the result in update.json and returns it. The watcher announces each new release once
    ("notified": the last one it did); `seen`: the person asked (Check for updates) and saw the answer, so a new
    release found now needs no notification."""
    try:
        info, failure, detail = local_state(config, fetch(config)), None, None
    except Exception as problem:
        info, failure, detail = {}, str(problem)[:240], str(problem)
    previous = read_state(config)                  # read after the fetch: another look may have ended meanwhile
    if failure:                                    # offline, no access, no upstream: record, never raise
        info = dict(previous, error=failure)
    info["checkedAt"] = now()
    # Each release is tried and notified once: keep the record, or a refusal would be retried (and notified) after
    # every check; a wait keeps its reason; a look while an update installs keeps its mark.
    for key in ("autoTried", "autoRetry", "autoResult", "autoWait", "notified", "installing", "touches"):
        if key in previous:
            info.setdefault(key, previous[key])
    if seen and info.get("behind"):
        info["notified"] = info.get("newVersion")
    if write:
        write_state(config, info)
        report_look(config, info, previous, detail)
    return info


NO_RELEASE = "No release to update to yet"             # the Errors panel's record while the upstream branch has none


def steps_may_work(config):
    """After an update: the steps background reviews were refused may be allowed now; their records close."""
    for name in [repo.get("name") for repo in config.get("repos") or [] if isinstance(repo, dict)]:
        if name:
            prwatch.recovered("background reviews", f"Background review of {name} #", state_dir=config["state_dir"],
                              prefix=True, repo=name)


def update_host(config):
    """The host updates come from (the app's releases, or the checkout's remote), or None (a local folder)."""
    if APP:
        found = app_upstream()
        return found[0] if found else None
    try:
        found = prwatch.remote_address(git("remote", "get-url", upstream(config)[0], check=False))
    except Exception:
        return None
    return found[0] if found else None


def report_look(config, info, previous, detail=None):
    """A look in the Errors panel (errors.log): a failed one, tried again in RETRY at most, marked recovered once a
    look works again; and a look that found no release on the upstream branch (this copy never updates then),
    marked recovered once one is there."""
    state, host = config["state_dir"], update_host(config)
    if info.get("error"):
        if host and prwatch.network_failure(info["error"], host, "update check", detail=detail, state_dir=state):
            return                                     # one record with the repos that cannot reach that host either
        prwatch.report("updates", "warning", f"Update check failed: {info['error']}", detail=detail or info["error"],
                       fix_hint="It is tried again in 30 min at most. Check for updates on the dashboard tries now.",
                       state_dir=state)
        return
    if previous.get("error"):
        prwatch.recovered("updates", f"Update check failed: {previous['error']}", state_dir=state)
    if host:
        prwatch.network_recovered(host, state_dir=state)
    if not info.get("newVersion") and info.get("app"):  # the desktop app follows releases with a DMG, no branch
        prwatch.report("updates", "info", NO_RELEASE, detail=f"{info.get('ref')} has no release with its DMG yet.",
                       fix_hint="Nothing to do: Update offers the first release once its DMG is attached.",
                       state_dir=state, recovers=True)
    elif not info.get("newVersion"):
        prwatch.report("updates", "info", NO_RELEASE, detail=f"{info.get('ref')} has no release tag (vX.Y.Z) yet.",
                       fix_hint="Nothing to do: Update offers the first release once it is out. If this copy should "
                                "follow another branch, set Update from branch in ⚙ Settings.",
                       state_dir=state, recovers=True)
    elif "newVersion" in previous and not previous["newVersion"]:     # the last look found none
        prwatch.recovered("updates", NO_RELEASE, state_dir=state)


def status(config):
    """update.json as last written, with the local part recomputed (a manual pull shows at once)."""
    saved = read_state(config)
    try:
        info = local_state(config)
    except Exception as failure:
        info = {"error": str(failure)[:240]}
    info["checkedAt"] = saved.get("checkedAt")
    if saved.get("error") and not info.get("error"):
        info["error"] = saved["error"]             # the last fetch failed: show why
    info["checkInterval"] = int(config.get("update_check_interval") or 0)
    info["autoUpdate"] = bool(config.get("auto_update"))
    info["showWhatsNew"] = config.get("update_show_whats_new") is not False   # What's new opens after an update
    for key in ("autoResult", "autoTried", "notified"):
        info[key] = saved.get(key)
    wait = saved.get("autoWait") or {}             # why the release offered now did not install by itself
    shown = info["autoUpdate"] and info.get("behind") and not prwatch.off_state(config)   # shut down: nothing tries
    info["autoWait"] = wait if shown and wait.get("release") == info.get("newVersion") else None
    info["installing"] = saved.get("installing") if installing_now(config) else None   # {version, app, at}
    return info


def installing_now(config):
    """True while an update runs (apply holds .update.lock): its "installing" mark is true only then, not one an
    update left that stopped half-way."""
    try:
        with open(os.path.join(config["state_dir"], ".update.lock"), "a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)      # released when the file closes
    except BlockingIOError:
        return True
    except OSError:                                # no state folder yet: nothing runs
        return False
    return False


def log_action(config, line):
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(os.path.join(config["state_dir"], "actions.log"), "a") as out:
        out.write(f"{now()} pr-watch {' '.join(str(line).split())}\n")


def apply(config, how="updated", jobs="ask"):
    """Fast-forwards to the newest release and re-applies. Returns {ok, message, steps, old, new, updated}, old and
    new the commits, and after an update "from" and "to", the versions; "retry" with a failure that may pass by
    itself (a fetch, a download). `how` starts the actions.log line ("updated", or "auto-updated" for an
    automatic update). `jobs`: what to do when the release changes job files while jobs run (hold())."""
    dry = os.environ.get("DRY_RUN") == "1"
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(os.path.join(config["state_dir"], ".update.lock"), "w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return {"ok": False, "retry": True, "busy": True, "message": "an update is already running"}
        try:
            info = local_state(config, fetch(config))
        except Exception as failure:
            return {"ok": False, "retry": True, "message": f"could not fetch the update: {failure}"}
        if info.get("error"):
            return {"ok": False, "message": info["error"]}
        if APP and not dry:                        # this look's releases: one whose DMG went is no update now
            remember(config, **info)
        release = info["newVersion"]
        if not release:
            return {"ok": True, "message": f"no release on {info['ref']} yet", "steps": [], "old": info["local"],
                    "new": info["local"], "updated": False}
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
        answer = hold(config, info, jobs)           # the app's files: compared once downloaded, if not yet
        if answer:
            return answer
        remember(config, installing={"version": release, "app": bool(APP), "at": now()})   # the page says so
        try:
            return install_app(config, info, how, jobs) if APP else fast_forward(config, info, how)
        finally:
            saved = read_state(config)
            saved.pop("installing", None)
            write_state(config, saved)


def fast_forward(config, info, how):
    """apply() for a git checkout: fast-forwards to the newest release and re-applies with the new code."""
    old, new, release = info["local"], info["remote"], info["newVersion"]
    span = f"{info['version']} -> {release}"
    try:
        kept = keep_skill_edits(config, REPO_DIR, sorted(set(changed_files("skills"))
                                                         & set(git("diff", "--name-only", old, new, "--", "skills")
                                                               .splitlines())), revert=True)
    except (OSError, RuntimeError) as failure:
        return {"ok": False, "message": f"not updated: your edits to the skills could not be kept ({failure})"}
    try:
        git("merge", "--ff-only", "--quiet", new)
    except RuntimeError as failure:
        return {"ok": False, "message": f"not updated: {prwatch.one_line(failure, 240)}"}
    # Re-apply with the code that just arrived: the new update.py knows what the new version needs.
    result = subprocess.run([sys.executable, os.path.join(HERE, "update.py"), "reapply", old, new],
                            capture_output=True, text=True, timeout=180, env=dict(os.environ))
    try:
        steps = kept + json.loads(result.stdout.strip().splitlines()[-1])["steps"]
    except (ValueError, IndexError, KeyError):
        steps = kept + [f"re-apply failed: {(result.stderr or result.stdout).strip()[:200]}"]
    ok = result.returncode == 0
    log_action(config, f"{how} {span} ({old[:7]} -> {new[:7]}): " + "; ".join(steps))
    if ok:
        steps_may_work(config)
    elif not unfinished(steps):                          # a watcher not loaded again: reapply's critical record
        prwatch.report("updates", "error", f"Updated {span}, but re-applying it failed",
                       detail="\n".join(steps + [result.stderr.strip()]), state_dir=config["state_dir"],
                       fix_hint="⚙ Settings → Re-run setup → Install applies it again.")
    write_state(config, dict(read_state(config), **local_state(config), checkedAt=now()))
    return {"ok": ok, "message": finished(span, steps, ok), "steps": steps, "old": old, "new": new,
            "from": info["version"], "to": release, "updated": True}


def look_now(config, broken, write=True):
    """POST /api/update/check: a look now (check(), seen), and with auto_update on and a newer release whether the
    page installs it at once ("install": on Update's path) or why not now ("notNow": not_now(); `broken`: a config.json
    that does not parse, which the setup step after the swap reads). Returns {ok, message, install, notNow}."""
    info = check(config, write=write, seen=True)
    ok, release, later, install = not info.get("error"), info.get("newVersion"), None, False
    message = info.get("error") or (f"{release} is available" if info.get("behind")
                                    else "up to date" if release else f"no release on {info.get('ref')} yet")
    if ok and info.get("behind") and config.get("auto_update"):
        running = [] if broken else in_the_way(config, info)
        later = f"{broken}: Undo last save first" if broken else jobfiles.why(running) if running else not_now(config, info)
        message = held_line(config, release, running) if running \
            else message + (f"; not installed now: {later}" if later else "; installing it now")
        install = not later
    return {"ok": ok, "message": message, "install": install, "notNow": later}


def not_now(config, info):
    """Why a release that Check for updates found (auto_update on) cannot be installed at once, but for a running job
    (in_the_way()), or None: then the page installs it on the Update button's safe path. `info` is the check's."""
    if installing_now(config):
        return "an update is already running"                    # e.g. the watcher's automatic one
    if info.get("dirty"):
        return "this copy has local changes"
    if info.get("ahead"):
        return f"this copy and {info.get('newVersion')} have diverged"
    return None


def release_groups(config, info):
    """What the newest release changes, ["jobs", "app"] or part of it (jobfiles.groups): a checkout's from git, the
    app's once its download was compared (install_app: update.json's "touches"); None while not known."""
    if not APP:
        return jobfiles.groups(git("diff", "--name-only", info["local"], info["remote"]).splitlines())
    known = read_state(config).get("touches") or {}
    return known.get("groups") if known.get("release") == info.get("newVersion") else None


def in_the_way(config, info):
    """The running jobs that use what the newest release changes (jobfiles.running()): none while it changes no job
    file, or while that is not known yet."""
    groups = release_groups(config, info)
    return jobfiles.running(config) if groups and "jobs" in groups else []


def held_line(config, release, running):
    """What a release that waits for running jobs says; with auto_update on, also on the Update button (autoWait)."""
    why = jobfiles.why(running)
    if config.get("auto_update"):
        wait_auto(config, release, why, jobs=[jobfiles.named(job) for job in running])
    return f"{release} found · not installed now: {why} · it installs when that ends, or press Update"


def hold(config, info, jobs):
    """apply()'s result when the release must not install now, else None. Only a release in_the_way() of jobs is held,
    by `jobs`: "wait" (the automatic update, Check for updates: tried again by itself), "ask" (Update: the page asks
    first, what it says in "ask"), "finish" (installs; the jobs end on this version's files, jobfiles.keep()), "stop"
    (stops the passes first, then as "finish")."""
    running = in_the_way(config, info)
    if running and jobs in ("finish", "stop"):
        try:
            if any(job["kept"] for job in (jobfiles.stop(config, running) if jobs == "stop" else running)):
                jobfiles.keep(config, info["version"])
        except OSError as failure:
            return {"ok": False, "message": f"not updated: the running jobs' files could not be kept ({failure})"}
    if not running or jobs in ("finish", "stop"):
        return None
    if jobs == "wait":
        return {"ok": False, "waits": True, "message": held_line(config, info["newVersion"], running)}
    return {"ok": False, "message": f"{info['newVersion']} not installed yet: {jobfiles.why(running)}", "ask": {
        "release": info["newVersion"], "from": info["version"], "running": [jobfiles.row(job) for job in running],
        "changes": [jobfiles.WORDS[name] for name in release_groups(config, info)]}}


def first_change(commit="HEAD"):
    """The first bullet of the newest changelog section (in a release, of its first change), without its
    Added/Changed/Fixed tag. The desktop app has no git: its own CHANGELOG.md, the new one after a swap."""
    entries = sections(read_file(os.path.join(REPO_DIR, "CHANGELOG.md"))) if APP else changelog(commit)
    if not entries:
        return ""
    lines = entries[0]["lines"] + [line for part in entries[0]["parts"] for line in part["lines"]]
    if not lines:
        return entries[0]["title"]
    line = re.sub(r"^\s*[-*]\s+", "", lines[0])
    return re.sub(r"^\*\*(Added|Changed|Fixed|Removed|Security)\*\*\s*", "", line).replace("`", "")


def next_look(config):
    """Seconds to the watcher's next try of a waiting automatic update: its next PR check, or its next start that
    looks for a release alone (every RELEASE_LOOK: Manual, after hours), whichever comes first."""
    return min(prwatch.check_every(config) or prwatch.RELEASE_LOOK, prwatch.RELEASE_LOOK)


def wait_auto(config, release, why, after=None, jobs=None):
    """An automatic update of `release` that does not install now and is tried again by itself: update.json's
    autoWait {release, why, at, next, jobs} (the Update button and its dialog say it; an older result is spent), and
    one actions.log line the first time per release and reason. `after`: seconds to the next try (default:
    next_look); `jobs`: the running jobs it waits for, by name (jobfiles.named)."""
    saved = read_state(config).get("autoWait") or {}
    if (saved.get("release"), saved.get("why")) != (release, why):
        log_action(config, f"auto-update of {release} not now: {why}")
    later = datetime.now(timezone.utc) + timedelta(seconds=after or next_look(config))
    remember(config, autoResult=None, autoWait={"release": release, "why": why, "at": now(), "jobs": jobs,
                                                "next": later.strftime("%Y-%m-%dT%H:%M:%SZ")})


def auto(config):
    """One automatic update attempt. Returns {"action": "none"|"deferred"|"busy"|"updated"|"unfinished"|"refused",
    "message"}. Tries each release once: a refusal (local changes, diverged) is not retried until a newer release,
    and the Update button stays, with the reason. "deferred": not now, tried again by itself, with no notification:
    a running job uses what it changes (hold()), or a failure that may pass by itself (a fetch, the app's download
    or its checks; again after RETRY), its reason in autoWait (wait_auto); or its DMG went after the look (no update
    until a look finds it whole). "busy": another update (Update on the dashboard) holds the lock: it installs, and says how it went;
    nothing is recorded or sent here."""
    if not config.get("auto_update"):
        return {"action": "none", "message": "auto_update is off"}
    try:
        info = local_state(config)
    except Exception as failure:
        return {"action": "none", "message": str(failure)[:200]}
    if info.get("error") or not info.get("behind"):
        return {"action": "none", "message": info.get("error") or "up to date"}
    release, saved = info["newVersion"], read_state(config)
    if saved.get("autoTried") == release:
        return {"action": "none", "message": f"already tried {release}"}
    later = saved.get("autoRetry") or {}
    if later.get("release") == release and age(later["at"]) < RETRY:
        return {"action": "deferred", "message": f"{release} is tried again {RETRY // 60} min after the last try"}
    result = apply(config, how="auto-updated", jobs="wait")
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
        log_action(config, f"auto-update not finished: {result['message']}")
        remember(config, autoTried=release, notified=release, autoWait=None,
                 autoResult={"ok": False, "message": message, "at": now()})
        return {"action": "unfinished", "message": message}
    elif result.get("ok"):
        if not APP or app_version() == release or os.environ.get("DRY_RUN") == "1":   # nothing to do after all
            return {"action": "none", "message": result.get("message")}                # (someone updated by hand)
        # Listed at the look, its DMG gone by the install (being replaced): no update now (apply kept its look), so
        # nothing is offered or said on the page; the look that finds it whole tries again.
        log_action(config, f"auto-update of {release} not now: {NOT_READY}")
        remember(config, autoWait=None)
        return {"action": "deferred", "message": f"{release}: {NOT_READY}; trying again at the next look"}
    elif result.get("retry"):                              # e.g. the workflow still replaces the DMG: again later
        reason = result.get("message", "").replace("not updated: ", "")
        wait_auto(config, release, reason, after=RETRY)
        remember(config, autoRetry={"release": release, "at": now()})
        return {"action": "deferred",
                "message": f"Update not installed yet: {reason}; trying again in {RETRY // 60} min"[:220]}
    else:
        reason = result.get("message", "refused").replace("not updated: ", "")
        text = f"Update not installed: {reason}"[:220]
        message = text
        log_action(config, f"auto-update refused: {reason}")
        prwatch.report("updates", "warning", f"Automatic update not installed: {reason}", state_dir=config["state_dir"],
                       fix_hint="Open Update on the dashboard: it says what to fix first.")
    remember(config, autoTried=release, notified=release, autoWait=None,
             autoResult={"ok": done, "message": message, "at": now()})
    if not os.environ.get("DRY_RUN") == "1" and not prwatch.after_hours(config):   # at night: the dialog says it
        prwatch.notify(dict(config, title=title), text, group="pr-watch-update",
                       subtitle=None if done else "Use Update on the dashboard")
    return {"action": "updated" if done else "refused", "message": message}


def new_release(release):
    """Why `release` cannot be the next release (not vX.Y.Z, a tag already, not newer than every release tag
    here), or None."""
    if not RELEASE.match(release):
        return f"{release or 'no version'}: a release is named like v1.2.0"
    tags = releases()
    if release in tags:
        return f"{release} exists already"
    if tags and release_key(release) <= release_key(tags[0]):
        return f"{release} is not newer than {tags[0]}, the newest release"
    return None


def changed(old, new, *paths):
    return bool(git("diff", "--name-only", old, new, "--", *paths))


def skill_names(commit):
    listing = git("ls-tree", "--name-only", f"{commit}:skills", check=False)
    return set(listing.split()) if listing else set()


def changed_files(*paths):
    """The tracked files of this checkout with local changes (under `paths`, when given)."""
    listing = git("status", "--porcelain", "--untracked-files=no", *(["--", *paths] if paths else []), strip=False)
    return [path for line in listing.splitlines() if line.strip() for path in line[3:].split(" -> ")]  # a rename: both


def keep_skill_edits(config, folder, files, revert=False):
    """Keeps the edited skill files `files` (paths under <folder>, "skills/<name>/...") that an update is about to
    replace in <state_dir>/skill-edits/<time>/<name>/..., says so in the Errors panel and in one notification
    (unless shut down or with Notifications off), and with revert=True undoes them in this checkout, so the
    fast-forward can go on. Returns the steps: one line, or none when nothing was edited. Raises OSError when a
    copy fails; then nothing was reverted."""
    if not files:
        return []
    kept = os.path.join(config["state_dir"], "skill-edits", datetime.now().strftime("%Y%m%d-%H%M%S"))
    copied = []
    try:
        for rel in files:
            source = os.path.join(folder, rel)
            if os.path.isfile(source):                 # an edit that deleted the file has nothing to keep
                target = os.path.join(kept, os.path.relpath(rel, "skills"))
                os.makedirs(os.path.dirname(target), exist_ok=True)
                shutil.copy2(source, target)
                copied.append(rel)
    except OSError:
        shutil.rmtree(kept, ignore_errors=True)         # no half-kept folder
        raise
    if revert:
        git("checkout", "HEAD", "--", *files)            # the index too: a staged edit also goes
    names = sorted({rel.split("/")[1] for rel in files})
    which = f"skill{'s' if len(names) > 1 else ''} {', '.join(names)}"
    where = f"kept in {kept}" if copied else "nothing to keep: you had deleted the files"
    prwatch.report("updates", "warning", f"The update replaced your edits to the {which}; {where}",
                   detail="\n".join(files), state_dir=config["state_dir"],
                   fix_hint="Copy back what you still need. These were edits to the checkout's own files; the skills "
                            "Claude uses are the copies in the state folder (skills/), and edits there stay across "
                            "updates.")
    if not prwatch.off_state(config) and prwatch.notifications_on(config) and not prwatch.after_hours(config):
        prwatch.notify(config, f"The update replaced your edits to the {which}; {where}.", group="pr-watch-skill-edits")
    return [f"your edits to the {which} {where}"]


RELOAD_FAILED = "watcher reload FAILED: "


def finished(span, steps, ok):
    """The message of an update that was installed: done, or what it did not finish."""
    if ok:
        return f"updated {span}"
    why = unfinished(steps)
    return f"updated {span}, but it did not finish: " + (
        f"the watcher could not be loaded again ({why}). Press Power on; if it fails again: ⚙ Settings → Re-run "
        "setup → Install" if why else "re-applying it failed. ⚙ Settings → Re-run setup → Install applies it again")


def unfinished(steps):
    """What keeps an update from being done, from reapply's steps: the watcher it could not load again, or None."""
    return next((step[len(RELOAD_FAILED):] for step in steps if step.startswith(RELOAD_FAILED)), None)


def reapply(config, before, after, commits=None, sources=()):
    """What install.sh would change after an update: the LaunchAgent, the Desktop app of a checkout (`commits`:
    (old, new); none for the desktop app, which was swapped whole), the installed skills (`before` and `after`:
    their names; `sources`: the app it replaced, see skillsync.update) and what an older version wrote in the repos
    (setup.clean_repos). Returns a list of short steps."""
    dry = os.environ.get("PR_WATCH_APPLY_DRY") == "1" or os.environ.get("DRY_RUN") == "1"
    home = os.path.expanduser("~")
    steps = []

    # LaunchAgent: re-render; reload only when the plist it would write differs from the one in use. One that runs
    # another copy stays there: only Install and Run it from here move it.
    plist = os.path.join(home, "Library", "LaunchAgents", config["label"] + ".plist")
    away = prwatch.watcher_elsewhere(config)
    if not os.path.exists(plist):
        steps.append("watcher not installed here, skipped")
    elif away:
        steps.append(prwatch.left_there(away))
    else:
        # Pause is gone: one an older version left is Manual from here on (check_interval 0, so the plist changes).
        # A pause until Resume of a much older version took the watcher out of launchd (and disabled it), so no
        # update came while it stood: it is loaded again.
        moved = os.path.exists(os.path.join(config["state_dir"], prwatch.PAUSE_FILE)) and not dry
        moved = moved and prwatch.pause_to_manual(config) is not None
        if moved:
            config = dict(config, check_interval=0)
        rendered = prwatch.render_plist(config)
        with open(plist) as current:
            same = current.read() == rendered
        unloaded = moved and not prwatch.agent_loaded(config["label"])
        if same and not unloaded:
            steps.append("watcher unchanged")
        elif dry:
            steps.append(f"would rewrite {os.path.basename(plist)} and reload the watcher")
        elif prwatch.off_state(config):                  # shut down: the new plist waits for Power on
            with open(plist + ".tmp", "w") as out:
                out.write(rendered)
            os.replace(plist + ".tmp", plist)
            steps.append("watcher plist rewritten; it stays off until you power it on")
        else:
            domain = f"gui/{os.getuid()}"
            prwatch.launchctl("bootout", f"{domain}/{config['label']}")
            with open(plist + ".tmp", "w") as out:
                out.write(rendered)
            os.replace(plist + ".tmp", plist)
            if unloaded:
                prwatch.launchctl("enable", f"{domain}/{config['label']}")
            loaded = prwatch.launchctl("bootstrap", domain, plist)
            if loaded.returncode == 0:
                steps.append("watcher reloaded")
            else:                                        # nothing checks, reviews or updates until it loads
                problem = "launchctl bootstrap failed: " + (prwatch.one_line(loaded.stderr or loaded.stdout, 160)
                                                            or f"exit status {loaded.returncode}")
                steps.append(RELOAD_FAILED + problem)
                prwatch.report("background job", "critical", f"The watcher is not loaded: {problem}",
                               detail=f"After the update: {loaded.stderr or loaded.stdout}",
                               state_dir=config["state_dir"],
                               fix_hint="Press Power on. If it fails again: ⚙ Settings → Re-run setup → Install.")

    # Desktop app of a checkout: rebuilt where one is installed (install.sh --no-app leaves none) when its code
    # changed, or when it is still the older AppleScript app.
    app = os.path.join(home, "Desktop", config["title"] + ".app")
    if commits and not os.path.isdir(app):
        steps.append("Desktop app not installed here, skipped")
    elif commits and os.path.exists(os.path.join(app, "Contents", "MacOS", "PR Watch")) \
            and not changed(*commits, "app", "bin/build-app.sh"):
        steps.append("Desktop app unchanged")
    elif commits and dry:
        steps.append(f"would rebuild {os.path.basename(app)}")
    elif commits:
        built = subprocess.run([os.path.join(REPO_DIR, "bin", "build-app.sh"), "--link", app], capture_output=True,
                               text=True, timeout=600)
        steps.append("Desktop app rebuilt" if built.returncode == 0 else
                     "Desktop app rebuild FAILED: " + prwatch.one_line(built.stderr or built.stdout, 120))

    # Skills: the installed copies merged with the new release; ones still linked into a copy of pr-watch (an
    # older install's) copied out first, with the edits made through the link (`sources`: the app it replaced).
    if dry:
        steps.append("would sync the installed skills")
    else:
        try:
            steps += skillsync.update(config, sources, added=after - before)
        except (OSError, subprocess.SubprocessError) as failure:     # the next update or Install tries again
            steps.append(f"skills not synced: {prwatch.one_line(str(failure), 120)}")
            prwatch.report("updates", "error", "The update could not sync the installed skills",
                           detail=str(failure), state_dir=config["state_dir"],
                           fix_hint="⚙ Settings → Re-run setup → Install syncs them again.")

    # Nothing in the repos: what an older version wrote in their folders goes (its hook in .claude/, the backups);
    # the PR list for sessions you open is one hook in ~/.claude/settings.json, kept pointing at this copy.
    try:
        import setup                                      # here: setup imports this module
        steps += setup.clean_repos(config, dry=dry, by="update: the old hook adopted")
        if config.get("session_list"):                    # the one hook, pointing at this copy
            status = setup.merge_hook(dry=dry, config=config)[0]
            if status != "present":
                steps.append(f"session hook: {status}")
    except Exception as failure:                          # an update never fails on it: the next one tries again
        steps.append(f"repo folders not cleaned: {prwatch.one_line(str(failure), 120)}")
    return steps


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    action = sys.argv[1]
    if action == "changelog":
        print(json.dumps(changelog(sys.argv[2] if len(sys.argv) > 2 else "HEAD"), indent=1))
        return
    if action == "cut":                                # bin/release.sh, also where no config.json is
        release = sys.argv[2] if len(sys.argv) > 2 else ""
        problem = new_release(release)
        if problem:
            sys.exit(problem)
        path = os.path.join(REPO_DIR, "CHANGELOG.md")
        with open(path) as source:
            text = source.read()
        try:
            text, notes = cut(text, release, date.today().isoformat())
        except ValueError as failure:
            sys.exit(str(failure))
        if "--dry-run" not in sys.argv:
            with open(path, "w") as out:
                out.write(text)
        print(notes, end="")
        return
    if action == "place":                              # bin/release.sh and bin/build-app.sh, also with no config
        found = place(sys.argv[2] if len(sys.argv) > 2 else "")
        if not found:
            sys.exit(1)
        print("/".join(found))
        return
    config = prwatch.load()
    if action == "status":
        print(json.dumps(status(config), indent=1))
    elif action == "check":
        print(json.dumps(check(config, write=os.environ.get("DRY_RUN") != "1"), indent=1))
    elif action == "quick-check":
        print(json.dumps(quick_check(config, write=os.environ.get("DRY_RUN") != "1"), indent=1))
    elif action == "apply":
        result = apply(config)
        print(json.dumps(result, indent=1))
        sys.exit(0 if result.get("ok") else 1)
    elif action == "reapply":
        old, new = sys.argv[2], sys.argv[3]
        steps = reapply(config, skill_names(old), skill_names(new), commits=(old, new))
        print(json.dumps({"steps": steps}))
        sys.exit(1 if unfinished(steps) else 0)
    elif action == "reapply-app":
        old = os.path.join(sys.argv[2], prwatch.APP_PART)
        steps = reapply(config, skillsync.names(old), skillsync.names(REPO_DIR), sources=(old,))
        print(json.dumps({"steps": steps}))
        sys.exit(1 if unfinished(steps) else 0)
    elif action == "auto":
        print(json.dumps(auto(config)))
    elif action == "summary":                          # one line for `pr-watch-ctl.sh status`
        info = status(config)
        if not info.get("version"):
            return
        line = f"Version: {info['version']}"
        if info.get("behind"):
            line += f", update available: {info['newVersion']} (update on the dashboard)"
        elif info.get("checkedAt") and info.get("ref") and not info.get("newVersion"):
            line += f", no release on {info['ref']} yet (last looked {info['checkedAt']})"
        elif info.get("checkedAt"):
            line += f", up to date (last looked {info['checkedAt']})"
        print(line)
    else:
        sys.exit(f"unknown action {action}")


if __name__ == "__main__":
    main()
