#!/usr/bin/env python3
"""Updates for this repo: find new commits on its upstream branch, fast-forward to them, re-apply.

Usage:
    update.py status                 what is known now (local git only, no network), as JSON
    update.py check                  fetch the upstream branch, write <state_dir>/update.json, print it
    update.py apply                  fetch, fast-forward only, then run `reapply` from the NEW code
    update.py reapply <old> <new>    re-apply what install.sh would change between two commits:
                                     Desktop app, LaunchAgent (only if its plist changed), skill links
    update.py changelog [<commit>]   the CHANGELOG.md sections of a commit (default HEAD), as JSON
    update.py summary                one line for `pr-watch-ctl.sh status`
    update.py auto                   automatic update (config "auto_update": true), started by the watcher
                                     after a periodic check found new commits: the same safe path as the
                                     Update button, once per upstream commit, never while a review runs
                                     here; one notification with what changed, or with why it was refused

CHANGELOG.md sections are "## <date> · <short sha> · <title>" (the sha may be missing on the newest one)
followed by bullets. The sections an update brings are the upstream ones whose date + title are not in
the local file; when there are none, the commit titles stand in.

    DRY_RUN=1            apply changes nothing: it says what it would do
    PR_WATCH_APPLY_DRY=1 apply fast-forwards git, but only reports the app / LaunchAgent / skills steps
                         (used by the tests, so a test never touches the real LaunchAgent)
    PR_WATCH_LOCAL_REMOTES_ONLY=1   fetch only from a remote that is a local folder (the test sandbox)
    PR_WATCH_REVIEW_PATTERN   what `pgrep -f` looks for to tell a review is running (default
                         "/bin/review-status.py", the status loop of a review pass)

The upstream branch is config "update_branch" ("main" = <remote>/main, or "origin/main"); empty means the
current branch's upstream. Only a fast-forward is ever done: local changes to tracked files, or local
commits that are not on the upstream branch, make `apply` refuse with the reason.
"""
import fcntl
import json
import os
import re
import subprocess
import sys
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import prwatch  # noqa: E402

REPO_DIR = prwatch.REPO_DIR
MAX_TITLES = 10
HEADING = re.compile(r"^##\s+(\d{4}-\d{2}-\d{2})\s+·\s+(?:`?([0-9a-f]{7,40})`?\s+·\s+)?(.+?)\s*$")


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
    """Fetches the upstream branch. An https remote falls back to gh as the credential helper."""
    remote, branch, _ = upstream(config)
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1":
        url = git("remote", "get-url", remote, check=False)
        if not (url.startswith("/") or url.startswith("file://")):
            raise RuntimeError(f"fetch skipped: {remote} is not a local folder (test sandbox)")
    try:
        git("fetch", "--quiet", remote, branch)
        return
    except (RuntimeError, subprocess.TimeoutExpired) as first:
        url = git("remote", "get-url", remote, check=False)
        if not url.startswith("https://"):
            raise RuntimeError(f"fetch failed: {first}") from None
    git("-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential", "fetch", "--quiet",
        remote, f"+refs/heads/{branch}:refs/remotes/{remote}/{branch}")


def changelog(commit="HEAD"):
    """The CHANGELOG.md sections of a commit: [{date, sha, title, lines}], newest first."""
    text = git("show", f"{commit}:CHANGELOG.md", check=False)
    entries = []
    for line in text.splitlines():
        heading = HEADING.match(line)
        if heading:
            date, sha, title = heading.groups()
            entries.append({"date": date, "sha": sha, "title": title, "lines": []})
        elif entries and line.strip():
            entries[-1]["lines"].append(line.rstrip())
    return entries


def new_entries(ref):
    """The upstream sections that are not in the local file (matched by date and title, not by sha)."""
    local = {(entry["date"], entry["title"]) for entry in changelog("HEAD")}
    return [entry for entry in changelog(ref) if (entry["date"], entry["title"]) not in local]


def local_state(config):
    """Everything that needs no network: versions, commits between HEAD and the upstream ref, local changes."""
    info = {"local": git("rev-parse", "HEAD"), "localDate": git("log", "-1", "--format=%cI", "HEAD")}
    info["localShort"] = info["local"][:7]
    info["dirty"] = [line[3:] for line in git("status", "--porcelain", "--untracked-files=no", strip=False).splitlines()
                     if line.strip()]
    current = changelog("HEAD")
    info["current"] = current[0] if current else None     # "What's new" for the running version
    try:
        _, _, ref = upstream(config)
        info["ref"] = ref
        info["remote"] = git("rev-parse", "--verify", f"{ref}^{{commit}}")
    except RuntimeError as failure:
        info.update({"ref": None, "remote": None, "behind": 0, "ahead": 0, "commits": [], "changes": [],
                     "error": str(failure)})
        return info
    info["remoteShort"] = info["remote"][:7]
    info["behind"] = int(git("rev-list", "--count", f"HEAD..{ref}"))
    info["ahead"] = int(git("rev-list", "--count", f"{ref}..HEAD"))
    log = git("log", f"--max-count={MAX_TITLES}", "--format=%h%x09%s", f"HEAD..{ref}")
    info["commits"] = [dict(zip(("sha", "title"), line.split("\t", 1))) for line in log.splitlines() if "\t" in line]
    info["changes"] = new_entries(ref) if info["behind"] else []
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


def due(config):
    """True when update_check_interval is on and the last check is older than it."""
    every = int(config.get("update_check_interval") or 0)
    if every <= 0:
        return False
    last = read_state(config).get("checkedAt")
    if not last:
        return True
    age = (datetime.now(timezone.utc) - datetime.strptime(last, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc))
    return age.total_seconds() >= every


def check(config, write=True):
    """Fetches, records the result in update.json and returns it. `new` is True the first time a given
    upstream commit is seen while behind (the caller notifies once per new upstream commit)."""
    previous = read_state(config)
    try:
        fetch(config)
        info = local_state(config)
    except Exception as failure:                   # offline, no access, no upstream: record, never raise
        info = dict(previous, error=str(failure)[:240])
    info["checkedAt"] = now()
    for key in ("autoTried", "autoResult"):       # an automatic update tries each upstream commit once: keep
        if key in previous:                        # the record, or a refusal would be retried (and notified)
            info.setdefault(key, previous[key])    # after every check
    info["new"] = bool(info.get("behind")) and info.get("remote") != previous.get("notifiedRemote")
    info["notifiedRemote"] = info.get("remote") if info["new"] else previous.get("notifiedRemote")
    if write:
        write_state(config, info)
    return info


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
    info["autoResult"] = saved.get("autoResult")
    return info


def log_action(config, line):
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(os.path.join(config["state_dir"], "actions.log"), "a") as out:
        out.write(f"{now()} pr-watch {' '.join(str(line).split())}\n")


def apply(config, how="updated"):
    """Fast-forwards to the upstream branch and re-applies. Returns {ok, message, steps, old, new}.
    `how` starts the actions.log line ("updated", or "auto-updated" for an automatic update)."""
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
        ref = info["ref"]
        if info["dirty"]:
            shown = ", ".join(info["dirty"][:5]) + (" …" if len(info["dirty"]) > 5 else "")
            return {"ok": False, "message": f"not updated: local changes to tracked files ({shown}). "
                                            "Commit or revert them, then update."}
        if info["ahead"] and info["behind"]:
            return {"ok": False, "message": f"not updated: this copy and {ref} have diverged "
                                            f"({info['ahead']} local commit(s) not on {ref}). Only a fast-forward "
                                            "is safe; rebase or reset the local commits first."}
        if not info["behind"]:
            extra = f" ({info['ahead']} local commit(s) not pushed)" if info["ahead"] else ""
            return {"ok": True, "message": f"already up to date at {info['localShort']}{extra}", "steps": [],
                    "old": info["local"], "new": info["local"], "updated": False}
        old, new, count = info["local"], info["remote"], info["behind"]
        if dry:
            return {"ok": True, "message": f"dry run: would fast-forward {old[:7]} -> {new[:7]} ({count} change(s))",
                    "steps": [], "old": old, "new": old, "updated": False}
        git("merge", "--ff-only", "--quiet", ref)
        # Re-apply with the code that just arrived: the new update.py knows what the new version needs.
        result = subprocess.run([sys.executable, os.path.join(HERE, "update.py"), "reapply", old, new],
                                capture_output=True, text=True, timeout=180, env=dict(os.environ))
        try:
            steps = json.loads(result.stdout.strip().splitlines()[-1])["steps"]
        except (ValueError, IndexError, KeyError):
            steps = [f"re-apply failed: {(result.stderr or result.stdout).strip()[:200]}"]
        ok = result.returncode == 0
        log_action(config, f"{how} {old[:7]} -> {new[:7]} ({count} change{'s' if count != 1 else ''}): "
                           + "; ".join(steps))
        write_state(config, dict(read_state(config), **local_state(config), checkedAt=now()))
        return {"ok": ok, "message": f"updated {old[:7]} -> {new[:7]} ({count} change{'s' if count != 1 else ''})",
                "steps": steps, "old": old, "new": new, "updated": True}


def review_running():
    """True while a review pass runs on this machine (its status loop keeps the lock on GitHub current)."""
    pattern = os.environ.get("PR_WATCH_REVIEW_PATTERN") or "/bin/review-status.py"
    return subprocess.run(["pgrep", "-f", pattern], capture_output=True).returncode == 0


def first_change(commit="HEAD"):
    """The first bullet of the newest changelog section, without its Added/Changed/Fixed tag."""
    entries = changelog(commit)
    if not entries or not entries[0]["lines"]:
        return entries[0]["title"] if entries else ""
    line = re.sub(r"^\s*[-*]\s+", "", entries[0]["lines"][0])
    return re.sub(r"^\*\*(Added|Changed|Fixed|Removed|Security)\*\*\s*", "", line).replace("`", "")


def auto(config):
    """One automatic update attempt. Returns {"action": "none"|"deferred"|"updated"|"refused", "message"}.
    Tries each upstream commit once: a refusal (local changes, diverged) is not retried until upstream moves,
    and the Update button stays, with the reason."""
    if not config.get("auto_update"):
        return {"action": "none", "message": "auto_update is off"}
    try:
        info = local_state(config)
    except Exception as failure:
        return {"action": "none", "message": str(failure)[:200]}
    if info.get("error") or not info.get("behind"):
        return {"action": "none", "message": info.get("error") or "up to date"}
    saved = read_state(config)
    if saved.get("autoTried") == info["remote"]:
        return {"action": "none", "message": f"already tried {info['remoteShort']}"}
    if review_running():
        return {"action": "deferred", "message": "a review is running; trying again at the next check"}
    result = apply(config, how="auto-updated")
    done = bool(result.get("ok") and result.get("updated"))
    title = config.get("title") or "PR watch"
    if done:
        new = result["new"][:7]
        text = f"PR watch updated to {new}: {first_change('HEAD')}"[:220]
        message = text
    elif result.get("ok"):                                 # nothing to do after all (someone updated by hand)
        return {"action": "none", "message": result.get("message")}
    else:
        reason = result.get("message", "refused").replace("not updated: ", "")
        text = f"Update not installed: {reason}"[:220]
        message = text
        log_action(config, f"auto-update refused: {reason}")
    write_state(config, dict(read_state(config), autoTried=info["remote"],
                             autoResult={"ok": done, "message": message, "at": now()}))
    if not os.environ.get("DRY_RUN") == "1":
        prwatch.notify(dict(config, title=title), text, group="pr-watch-update",
                       subtitle=None if done else "Use Update on the dashboard")
    return {"action": "updated" if done else "refused", "message": message}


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
    config = prwatch.load()
    action = sys.argv[1]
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
    elif action == "changelog":
        print(json.dumps(changelog(sys.argv[2] if len(sys.argv) > 2 else "HEAD"), indent=1))
    elif action == "auto":
        print(json.dumps(auto(config)))
    elif action == "summary":                          # one line for `pr-watch-ctl.sh status`
        info = status(config)
        if not info.get("localShort"):
            return
        line = f"Version: {info['localShort']}"
        if info.get("behind"):
            line += f", update available: {info['behind']} change(s) on {info.get('ref')} (update on the dashboard)"
        elif info.get("checkedAt"):
            line += f", up to date (last looked {info['checkedAt']})"
        print(line)
    else:
        sys.exit(f"unknown action {action}")


if __name__ == "__main__":
    main()
