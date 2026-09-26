#!/usr/bin/env python3
"""Updates for this repo: find a new release on its upstream branch, fast-forward to it, re-apply.

A release is a tag vX.Y.Z on the upstream branch (bin/release.sh cuts one). An update is offered only for a
release newer than the one this copy runs, and installs exactly that release, never the branch head.

Usage:
    update.py status                 what is known now (local git only, no network), as JSON
    update.py check                  fetch the upstream branch and its release tags, write
                                     <state_dir>/update.json, print it (a failed fetch, or no release on the
                                     upstream branch, also goes to errors.log, the dashboard's Errors panel)
    update.py apply                  fetch, fast-forward only to the newest release, then run `reapply` from
                                     the NEW code
    update.py reapply <old> <new>    re-apply what install.sh would change between two commits:
                                     Desktop app, LaunchAgent (only if its plist changed), skill links
    update.py changelog [<commit>]   the CHANGELOG.md sections of a commit (default HEAD), as JSON
    update.py cut <vX.Y.Z> [--dry-run]   bin/release.sh's changelog step: checks that the version is newer
                                     than every release tag here and that CHANGELOG.md starts with a
                                     "## Unreleased" section that says something, turns that heading into
                                     "## vX.Y.Z · <today>" (not with --dry-run) and prints the section: the
                                     release notes
    update.py summary                one line for `pr-watch-ctl.sh status`
    update.py auto                   automatic update (config "auto_update": true), started by the watcher
                                     once a check found a new release: the same safe path as the Update
                                     button, once per release, never while a review runs here; one
                                     notification with what changed, or with why it was refused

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
    PR_WATCH_LOCAL_REMOTES_ONLY=1   fetch only from a remote that is a local folder (the test sandbox)
    PR_WATCH_REVIEW_PATTERN   what `pgrep -f` looks for to tell a review is running (default
                         "/bin/review-status.py", the status loop of a review pass)

The upstream branch is config "update_branch" ("main" = <remote>/main, or "origin/main"); empty means the
current branch's upstream. Only a fast-forward is ever done: local changes to tracked files, or local
commits that are not in the new release, make `apply` refuse with the reason.
"""
import fcntl
import json
import os
import re
import subprocess
import sys
from datetime import date, datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import prwatch  # noqa: E402

REPO_DIR = prwatch.REPO_DIR
MAX_TITLES = 10
RETRY = 1800                                           # a look that failed is tried again after this long at most
RELEASE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")
# CHANGELOG.md headings: a release, the changes not released yet, a section from before releases, one change
RELEASE_HEADING = re.compile(r"^##\s+(v\d+\.\d+\.\d+)\s+·\s+(\d{4}-\d{2}-\d{2})\s*$")
UNRELEASED = re.compile(r"^##\s+Unreleased\s*$")
HEADING = re.compile(r"^##\s+(\d{4}-\d{2}-\d{2})\s+·\s+(?:`?([0-9a-f]{7,40})`?\s+·\s+)?(.+?)\s*$")
PART = re.compile(r"^###\s+(.+?)\s*$")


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
    its start and a click on Check for updates) fail to lock the ref, so a second one waits for the first."""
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
    text = git("show", f"{commit}:CHANGELOG.md", check=False)
    entries, entry, into = [], None, None
    for line in text.splitlines():
        release, dated = RELEASE_HEADING.match(line), HEADING.match(line)
        if release or dated or UNRELEASED.match(line):
            version, day = release.groups() if release else (None, dated and dated.group(1))
            entry = {"version": version, "date": day, "sha": dated and dated.group(2),
                     "title": version or (dated.group(3) if dated else "Unreleased"), "lines": [], "parts": []}
            entries.append(entry)
            into = entry["lines"]
        elif line.startswith("## "):                   # a heading of no known kind: its lines belong to no section
            entry = into = None
        elif entry and PART.match(line):
            entry["parts"].append({"title": PART.match(line).group(1), "lines": []})
            into = entry["parts"][-1]["lines"]
        elif into is not None and line.strip():
            into.append(line.rstrip())
    return entries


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


def local_state(config):
    """Everything that needs no network: the version here, the newest release on the upstream ref (as last
    fetched), the commits and release sections between them, local changes. `behind` counts the commits up to
    the newest release, and only when it is newer than the release here."""
    info = {"local": git("rev-parse", "HEAD"), "localDate": git("log", "-1", "--format=%cI", "HEAD")}
    info["localShort"] = info["local"][:7]
    info["version"], info["release"] = version("HEAD")
    info["dirty"] = [line[3:] for line in git("status", "--porcelain", "--untracked-files=no", strip=False).splitlines()
                     if line.strip()]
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
    try:
        with open(state_file(config)) as saved:
            return json.load(saved)
    except (OSError, ValueError):
        return {}


def write_state(config, data):
    os.makedirs(config["state_dir"], exist_ok=True)
    path = state_file(config)
    with open(path + ".tmp", "w") as out:
        json.dump(data, out, indent=1, sort_keys=True)
    os.replace(path + ".tmp", path)


def remember(config, **fields):
    write_state(config, dict(read_state(config), **fields))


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
    age = (datetime.now(timezone.utc) - datetime.strptime(last, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc))
    return age.total_seconds() >= every


def check(config, write=True, seen=False):
    """Fetches, records the result in update.json and returns it. The watcher announces each new release once
    ("notified": the last one it did); `seen`: the person asked (Check for updates) and saw the answer, so a new
    release found now needs no notification."""
    try:
        fetch(config)
        info, failure, detail = local_state(config), None, None
    except Exception as problem:
        info, failure, detail = {}, str(problem)[:240], str(problem)
    previous = read_state(config)                  # read after the fetch: another look may have ended meanwhile
    if failure:                                    # offline, no access, no upstream: record, never raise
        info = dict(previous, error=failure)
    info["checkedAt"] = now()
    for key in ("autoTried", "autoResult", "notified"):   # each release is tried and notified once: keep the
        if key in previous:                                # record, or a refusal would be retried (and notified)
            info.setdefault(key, previous[key])            # after every check
    if seen and info.get("behind"):
        info["notified"] = info.get("newVersion")
    if write:
        write_state(config, info)
        report_look(config, info, previous, detail)
    return info


NO_RELEASE = "No release to update to yet"             # the Errors panel's record while the upstream branch has none


def report_look(config, info, previous, detail=None):
    """A look in the Errors panel (errors.log): a failed one, tried again in RETRY at most, marked recovered once a
    look works again; and a look that found no release on the upstream branch (this copy never updates then),
    marked recovered once one is there."""
    state = config["state_dir"]
    if info.get("error"):
        prwatch.report("updates", "warning", f"Update check failed: {info['error']}", detail=detail or info["error"],
                       fix_hint="It is tried again in 30 min at most. Check for updates on the dashboard tries now.",
                       state_dir=state)
        return
    if previous.get("error"):
        prwatch.recovered("updates", f"Update check failed: {previous['error']}", state_dir=state)
    if not info.get("newVersion"):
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
    for key in ("autoResult", "autoTried", "notified"):
        info[key] = saved.get(key)
    return info


def log_action(config, line):
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(os.path.join(config["state_dir"], "actions.log"), "a") as out:
        out.write(f"{now()} pr-watch {' '.join(str(line).split())}\n")


def apply(config, how="updated"):
    """Fast-forwards to the newest release and re-applies. Returns {ok, message, steps, old, new, updated}, old and
    new the commits, and after an update "from" and "to", the versions. `how` starts the actions.log line
    ("updated", or "auto-updated" for an automatic update)."""
    dry = os.environ.get("DRY_RUN") == "1"
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(os.path.join(config["state_dir"], ".update.lock"), "w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return {"ok": False, "message": "an update is already running"}
        try:
            fetch(config)
        except Exception as failure:
            return {"ok": False, "message": f"could not fetch the update: {failure}"}
        info = local_state(config)
        if info.get("error"):
            return {"ok": False, "message": info["error"]}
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
        old, new, span = info["local"], info["remote"], f"{info['version']} -> {release}"
        if dry:
            return {"ok": True, "message": f"dry run: would fast-forward {span} ({info['behind']} commit(s))",
                    "steps": [], "old": old, "new": old, "updated": False}
        git("merge", "--ff-only", "--quiet", new)
        # Re-apply with the code that just arrived: the new update.py knows what the new version needs.
        result = subprocess.run([sys.executable, os.path.join(HERE, "update.py"), "reapply", old, new],
                                capture_output=True, text=True, timeout=180, env=dict(os.environ))
        try:
            steps = json.loads(result.stdout.strip().splitlines()[-1])["steps"]
        except (ValueError, IndexError, KeyError):
            steps = [f"re-apply failed: {(result.stderr or result.stdout).strip()[:200]}"]
        ok = result.returncode == 0
        log_action(config, f"{how} {span} ({old[:7]} -> {new[:7]}): " + "; ".join(steps))
        if not ok:
            prwatch.report("updates", "error", f"Updated {span}, but re-applying it failed",
                           detail="\n".join(steps + [result.stderr.strip()]), state_dir=config["state_dir"],
                           fix_hint="⚙ Settings → Re-run setup → Install applies it again.")
        write_state(config, dict(read_state(config), **local_state(config), checkedAt=now()))
        return {"ok": ok, "message": f"updated {span}", "steps": steps, "old": old, "new": new,
                "from": info["version"], "to": release, "updated": True}


def review_running():
    """True while a review pass runs on this machine (its status loop keeps the lock on GitHub current)."""
    pattern = os.environ.get("PR_WATCH_REVIEW_PATTERN") or "/bin/review-status.py"
    return subprocess.run(["pgrep", "-f", pattern], capture_output=True).returncode == 0


def first_change(commit="HEAD"):
    """The first bullet of the newest changelog section (in a release, of its first change), without its
    Added/Changed/Fixed tag."""
    entries = changelog(commit)
    if not entries:
        return ""
    lines = entries[0]["lines"] + [line for part in entries[0]["parts"] for line in part["lines"]]
    if not lines:
        return entries[0]["title"]
    line = re.sub(r"^\s*[-*]\s+", "", lines[0])
    return re.sub(r"^\*\*(Added|Changed|Fixed|Removed|Security)\*\*\s*", "", line).replace("`", "")


def auto(config):
    """One automatic update attempt. Returns {"action": "none"|"deferred"|"updated"|"refused", "message"}.
    Tries each release once: a refusal (local changes, diverged) is not retried until a newer release, and the
    Update button stays, with the reason."""
    if not config.get("auto_update"):
        return {"action": "none", "message": "auto_update is off"}
    try:
        info = local_state(config)
    except Exception as failure:
        return {"action": "none", "message": str(failure)[:200]}
    if info.get("error") or not info.get("behind"):
        return {"action": "none", "message": info.get("error") or "up to date"}
    release = info["newVersion"]
    if read_state(config).get("autoTried") == release:
        return {"action": "none", "message": f"already tried {release}"}
    if review_running():
        return {"action": "deferred", "message": "a review is running; trying again at the next check"}
    result = apply(config, how="auto-updated")
    done = bool(result.get("ok") and result.get("updated"))
    title = config.get("title") or "PR watch"
    if done:
        release = result["to"]                             # the newest release now, maybe newer than the look's
        text = f"PR watch updated to {release}: {first_change('HEAD')}"[:220]
        message = text
    elif result.get("ok"):                                 # nothing to do after all (someone updated by hand)
        return {"action": "none", "message": result.get("message")}
    else:
        reason = result.get("message", "refused").replace("not updated: ", "")
        text = f"Update not installed: {reason}"[:220]
        message = text
        log_action(config, f"auto-update refused: {reason}")
        prwatch.report("updates", "warning", f"Automatic update not installed: {reason}", state_dir=config["state_dir"],
                       fix_hint="Open Update on the dashboard: it says what to fix first.")
    remember(config, autoTried=release, notified=release, autoResult={"ok": done, "message": message, "at": now()})
    if not os.environ.get("DRY_RUN") == "1":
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


def cut(text, release, day):
    """bin/release.sh's changelog step on the text of CHANGELOG.md: (the new text, the release notes). Its first
    section must be "## Unreleased" and say something: that heading becomes "## <release> · <day>", and what is
    under it (the ### changes) stays, and is the notes."""
    lines = text.split("\n")
    top = next((i for i, line in enumerate(lines) if line.startswith("## ")), None)
    if top is None or not UNRELEASED.match(lines[top]):
        raise ValueError('CHANGELOG.md does not start with a "## Unreleased" section: add the changes there')
    end = next((i for i in range(top + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
    notes = "\n".join(lines[top + 1:end]).strip()
    if not notes:
        raise ValueError('the "## Unreleased" section of CHANGELOG.md is empty')
    lines[top] = f"## {release} · {day}"
    return "\n".join(lines), notes + "\n"


def changed(old, new, *paths):
    return bool(git("diff", "--name-only", old, new, "--", *paths))


def skill_names(commit):
    listing = git("ls-tree", "--name-only", f"{commit}:skills", check=False)
    return set(listing.split()) if listing else set()


def reapply(config, old, new):
    """What install.sh would change after moving from `old` to `new`. Returns a list of short steps."""
    dry = os.environ.get("PR_WATCH_APPLY_DRY") == "1" or os.environ.get("DRY_RUN") == "1"
    home = os.path.expanduser("~")
    steps = []

    # LaunchAgent: re-render; reload only when the plist it would write differs from the one in use.
    plist = os.path.join(home, "Library", "LaunchAgents", config["label"] + ".plist")
    if not os.path.exists(plist):
        steps.append("watcher not installed here, skipped")
    else:
        rendered = prwatch.render_plist(config)
        with open(plist) as current:
            same = current.read() == rendered
        if same:
            steps.append("watcher unchanged")
        elif dry:
            steps.append(f"would rewrite {os.path.basename(plist)} and reload the watcher")
        elif (prwatch.pause_state(config) or {"until": 1})["until"] is None:   # paused until Resume: load it then
            with open(plist + ".tmp", "w") as out:
                out.write(rendered)
            os.replace(plist + ".tmp", plist)
            steps.append("watcher paused: its new settings load on Resume")
        else:
            domain = f"gui/{os.getuid()}"
            prwatch.launchctl("bootout", f"{domain}/{config['label']}")
            with open(plist + ".tmp", "w") as out:
                out.write(rendered)
            os.replace(plist + ".tmp", plist)
            loaded = prwatch.launchctl("bootstrap", domain, plist)
            steps.append("watcher reloaded" if loaded.returncode == 0
                         else "watcher reload FAILED: " + loaded.stderr.strip()[:120])

    # Desktop app: rebuilt only where one is installed (install.sh --no-app leaves none).
    app = os.path.join(home, "Desktop", config["title"] + ".app")
    if not os.path.isdir(app):
        steps.append("Desktop app not installed here, skipped")
    elif dry:
        steps.append(f"would recompile {os.path.basename(app)}")
    else:
        with open(os.path.join(REPO_DIR, "dashboard", "launch.applescript")) as source:
            script = (source.read().replace("__REPO_DIR__", REPO_DIR).replace("__STATE_DIR__", config["state_dir"])
                      .replace("__CONFIG__", prwatch.config_path()))
        temp = os.path.join(config["state_dir"], ".launch.applescript")
        with open(temp, "w") as out:
            out.write(script)
        # osacompile picks the format from the extension: build a hidden .app next to the real one, then swap.
        fresh = os.path.join(os.path.dirname(app), "." + os.path.basename(app)[:-4] + ".updating.app")
        subprocess.run(["rm", "-rf", fresh])
        built = subprocess.run(["osacompile", "-o", fresh, temp], capture_output=True, text=True)
        os.remove(temp)
        if built.returncode == 0 and os.path.isdir(os.path.join(fresh, "Contents")):
            subprocess.run(["rm", "-rf", app])
            os.replace(fresh, app)
            steps.append("Desktop app recompiled")
        else:
            steps.append("Desktop app recompile FAILED: " + built.stderr.strip()[:120])

    # Skills: only when the set of skills changed, and only links that point into this repo.
    before, after = skill_names(old), skill_names(new)
    skills_dir = os.path.join(home, ".claude", "skills")
    ours = os.path.join(REPO_DIR, "skills")
    linked = [name for name in before | after
              if os.path.islink(os.path.join(skills_dir, name))
              and os.path.realpath(os.path.join(skills_dir, name)).startswith(os.path.realpath(ours) + os.sep)]
    if before == after:
        steps.append("skills unchanged")
    elif not linked:
        steps.append("skills changed; none are linked here (install.sh --skills links them)")
    else:
        for name in sorted(after - before):
            target = os.path.join(skills_dir, name)
            if os.path.lexists(target):
                steps.append(f"skill {name}: {target} exists, left alone")
            elif dry:
                steps.append(f"would link skill {name}")
            else:
                os.symlink(os.path.join(ours, name), target)
                steps.append(f"skill {name} linked")
        for name in sorted(before - after):
            target = os.path.join(skills_dir, name)
            if name in linked:
                if dry:
                    steps.append(f"would remove the link to the removed skill {name}")
                else:
                    os.remove(target)
                    steps.append(f"link to the removed skill {name} removed")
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
    config = prwatch.load()
    if action == "status":
        print(json.dumps(status(config), indent=1))
    elif action == "check":
        print(json.dumps(check(config, write=os.environ.get("DRY_RUN") != "1"), indent=1))
    elif action == "apply":
        result = apply(config)
        print(json.dumps(result, indent=1))
        sys.exit(0 if result.get("ok") else 1)
    elif action == "reapply":
        print(json.dumps({"steps": reapply(config, sys.argv[2], sys.argv[3])}))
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
