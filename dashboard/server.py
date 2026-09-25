#!/usr/bin/env python3
"""Local dashboard for the PR watch (every repo in config.json).

Usage:
    server.py            start on 127.0.0.1, a free port, and print the URL
    server.py --open     same, and open the browser; if a dashboard is already running, just open it

Every request needs the random token that is in the URL (?t=...), so no other site can read the
status or press a button. The server stops after 15 minutes without a request; an open page
refreshes every 10 s, so it stays up while someone is looking at it.

    GET  /                 index.html
    GET  /api/status       watcher (with its interval, for the countdown), repos with their PRs,
                           timeline (GitHub data cached for 20 s)
    POST /api/action       {"action": "pause|resume|run|blocker-on|blocker-off|notify-on|notify-off|
                                        auto-review-on|auto-review-off|open-events|open-log"}, or
                           {"action": "repo-blocker-on|repo-blocker-off|repo-auto-review-on|
                                        repo-auto-review-off", "repo": "<short name>"}
                           -> pr-watch-ctl.sh
    GET  /api/config       config.json as saved (paths not expanded)
    POST /api/config       {"config": {...}, "check": true|false}: validates every field (each repo must be
                           readable with gh on its host); check=true stops there. Otherwise the old file
                           goes to config.json.bak, the new one is written atomically, and a changed
                           check_interval or label rewrites the LaunchAgent plist and reloads it.
    POST /api/config/rollback   puts config.json.bak back (and reloads the LaunchAgent if needed)
    POST /api/unblock      {"repo": "<short name>", "pr": <number>}: dismisses every standing
                           CHANGES_REQUESTED of the reviewer ("me") on that PR ("unblocked from the dashboard
                           <UTC>") and records the PR's head in <watch-dir>/unblocked.json, so the watcher
                           does not block it again until a new push. DRY_RUN=1: says what it would dismiss,
                           changes nothing.
    POST /api/update/check fetches the upstream branch now (bin/update.py check) and returns the update info
    POST /api/update       fast-forwards this repo to its upstream branch (bin/update.py apply): refused, with
                           the reason, when tracked files have local changes or the branches diverged. After an
                           update the server restarts itself on the same port and token, so an open page
                           reconnects on its own and then reloads with the new version.

/api/status also carries "version" (this repo's commit, date, "What's new" from CHANGELOG.md) and "update"
(commits behind the upstream branch, their changelog sections, when it was last checked).
"""
import fcntl
import json
import os
import plistlib
import re
import secrets
import signal
import subprocess
import sys
import threading
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from html import escape
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HOME = os.path.expanduser("~")
HERE = os.path.dirname(os.path.abspath(__file__))
BIN = os.path.join(os.path.dirname(HERE), "bin")
sys.path.insert(0, BIN)
import prwatch  # noqa: E402
import update  # noqa: E402

SETTINGS = prwatch.load()
LABEL = SETTINGS["label"]
WATCH_DIR = SETTINGS["state_dir"]
PLIST = os.path.join(HOME, "Library", "LaunchAgents", LABEL + ".plist")
CTL = os.path.join(BIN, "pr-watch-ctl.sh")
WATCH = os.path.join(BIN, "watch-prs.py")
RUNFILE = os.path.join(WATCH_DIR, ".dashboard.json")
UNBLOCKED = os.path.join(WATCH_DIR, "unblocked.json")
DRY_RUN = os.environ.get("DRY_RUN") == "1"
IDLE_SECONDS = 15 * 60
CACHE_SECONDS = 20
ACTIONS = {"pause": "pause", "resume": "resume", "run": "run", "blocker-on": "blocker-on",
           "blocker-off": "blocker-off", "notify-on": "notify-on", "notify-off": "notify-off",
           "auto-review-on": "auto-review-on", "auto-review-off": "auto-review-off",
           "open-events": "events", "open-log": "log"}
REPO_ACTIONS = {"repo-blocker-on": "blocker-on", "repo-blocker-off": "blocker-off",
                "repo-auto-review-on": "auto-review-on", "repo-auto-review-off": "auto-review-off"}
REBASE_ASK = ("Checks ran against ", "The branch conflicts with ")
NOT_CI = ("slack",)                      # notification workflows are not checks

# The caller's PATH first (their gh wins); Homebrew's usual places only as a fallback for a bare launchd env.
os.environ["PATH"] = os.environ.get("PATH", "/usr/bin:/bin:/usr/sbin:/sbin") + ":/opt/homebrew/bin:/usr/local/bin"
os.environ["PR_WATCH_CONFIG"] = prwatch.config_path()     # the helper scripts read the same config

# A server restarted after an update takes over its predecessor's port and token, so the open page reconnects.
HANDOVER_PORT = int(os.environ.pop("PR_WATCH_DASH_PORT", "0") or 0)
TOKEN = os.environ.pop("PR_WATCH_DASH_TOKEN", "") or secrets.token_urlsafe(18)
SERVER = None
RESTART = {"requested": threading.Event(), "handed_over": threading.Event()}
last_request = time.time()
cache = {"at": 0.0, "data": None}
cache_lock = threading.Lock()
refreshing = threading.Lock()


def gh(host, *args):
    return prwatch.gh(host, *args, timeout=60)


def utc(text):
    return datetime.strptime(text, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)


def repos_config():
    """Re-read on every call: blocker switches change config.json while the server runs."""
    return prwatch.load()["repos"]


def interval():
    """The watcher's StartInterval from its plist, so the page can count down to the next check."""
    try:  # the plist is what launchd really uses; config.json is the fallback
        with open(PLIST, "rb") as plist:
            return int(plistlib.load(plist).get("StartInterval", 60))
    except (OSError, ValueError, plistlib.InvalidFileException):
        return int(SETTINGS.get("check_interval", 60))


def watcher():
    running = subprocess.run(["launchctl", "print", f"gui/{os.getuid()}/{LABEL}"],
                             capture_output=True).returncode == 0
    last, ago = None, None
    try:
        with open(os.path.join(WATCH_DIR, ".pr-watchd.last")) as stamp:
            last = stamp.read().strip()
        ago = int((datetime.now(timezone.utc) - utc(last)).total_seconds())
    except (OSError, ValueError):
        pass
    checking = False                                      # a cycle holds this lock while it runs
    try:
        with open(os.path.join(WATCH_DIR, ".pr-watchd.lock"), "a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            fcntl.flock(lock, fcntl.LOCK_UN)
    except BlockingIOError:
        checking = True
    except OSError:
        pass
    return {"running": running, "lastCheck": last, "secondsAgo": ago, "interval": interval(), "checking": checking,
            "blocker": not os.path.exists(os.path.join(WATCH_DIR, ".pr-watchd.no-block")),
            "notify": not os.path.exists(os.path.join(WATCH_DIR, ".pr-watchd.no-notify"))}


def ci_of(config, head, main):
    runs = (gh(config["host"], "api", f"repos/{config['repo']}/actions/runs?head_sha={head}&event=pull_request&per_page=30")
            or {}).get("workflow_runs", [])
    newest = {}
    for run in runs:                                      # newest first; keep one per workflow
        if any(word in run["name"].lower() for word in NOT_CI):
            continue
        newest.setdefault(run["name"], run)
    if not newest:
        return {"state": "none", "onLatestMain": None, "runs": []}
    states = []
    for run in newest.values():
        if run["status"] != "completed":
            states.append("running")
        elif run["conclusion"] in ("success", "skipped", "neutral"):
            states.append("green")
        else:
            states.append("red")
    state = "running" if "running" in states else ("red" if "red" in states else "green")
    bases = [run["pull_requests"][0]["base"]["sha"] for run in newest.values() if run.get("pull_requests")]
    return {"state": state, "onLatestMain": all(base == main for base in bases) if bases else None,
            "runs": [{"name": name, "state": s} for name, s in zip(newest, states)]}


def reviews_of(config, number):
    reviews = gh(config["host"], "api", f"repos/{config['repo']}/pulls/{number}/reviews?per_page=100") or []
    mine_all = sorted((r for r in reviews if r["user"]["login"] == config["me"]),
                      key=lambda r: (r.get("submitted_at") or "", r["id"]))
    mine = [r for r in mine_all if r["state"] == "CHANGES_REQUESTED"]
    live_lock = any("reviewing" in (r.get("body") or "")[:80] for r in mine)
    decisive = [r for r in mine_all if r["state"] in ("APPROVED", "CHANGES_REQUESTED", "DISMISSED")]
    # only a rebase request that is still our latest decisive review blocks (GitHub counts the latest)
    rebase = bool(decisive) and decisive[-1]["state"] == "CHANGES_REQUESTED" \
        and (decisive[-1].get("body") or "").startswith(REBASE_ASK)
    my_requests = len(mine)                               # standing change requests the Unblock button dismisses
    latest = {}
    for review in reviews:                                # the latest verdict per reviewer
        if review["state"] in ("APPROVED", "CHANGES_REQUESTED", "DISMISSED"):
            latest[review["user"]["login"]] = review
    changes = any(r["state"] == "CHANGES_REQUESTED"
                  and "reviewing" not in (r.get("body") or "")[:80]
                  and not (r.get("body") or "").startswith(REBASE_ASK)
                  for r in latest.values())
    return live_lock, rebase, changes, my_requests


def waiting(name):
    out = subprocess.run([sys.executable, WATCH, "check", name], capture_output=True, text=True, timeout=120).stdout
    reasons = {}
    for line in out.splitlines():
        if line.startswith("PR ") and "): " in line:
            number = line.split()[1]
            reasons[number] = line.split("): ", 1)[1]
    return reasons


def repo_data(config, pool):
    """One repo's PRs; every GitHub call goes to the shared pool, so all repos load at once."""
    repo, host = config["repo"], config["host"]
    branch = gh(host, "api", f"repos/{repo}", "--jq", "{b: .default_branch}")["b"]
    main = gh(host, "api", f"repos/{repo}/branches/{branch}", "--jq", "{sha: .commit.sha}")["sha"]
    listed = gh(host, "pr", "list", "-R", repo, "--state", "open", "--json",
                "number,title,author,url,additions,deletions,headRefOid,isDraft,mergeable,reviewDecision,baseRefName") or []
    others = [pr for pr in sorted(listed, key=lambda p: p["number"]) if pr["author"]["login"] != config["me"]]
    pending = pool.submit(waiting, config["name"])
    reviews = {pr["number"]: pool.submit(reviews_of, config, pr["number"]) for pr in others}
    cis = {pr["number"]: pool.submit(ci_of, config, pr["headRefOid"], main) for pr in others}
    reasons = pending.result()
    prs = []
    for pr in others:
        live_lock, rebase, changes, my_requests = reviews[pr["number"]].result()
        prs.append({
            "number": pr["number"], "title": pr["title"], "author": pr["author"]["login"], "url": pr["url"],
            "lines": pr["additions"] + pr["deletions"], "head": pr["headRefOid"][:7], "base": pr["baseRefName"],
            "draft": pr["isDraft"], "mergeable": pr["mergeable"], "reviewDecision": pr["reviewDecision"] or None,
            "liveLock": live_lock, "rebaseBlock": rebase, "changesRequested": changes, "myRequests": my_requests,
            "unblockedByMe": unblocked().get(f"{config['name']}#{pr['number']}") == pr["headRefOid"],
            "ci": cis[pr["number"]].result(), "waitingForReview": reasons.get(str(pr["number"])),
            "defaultBranch": branch,
        })
    return {"name": config["name"], "repo": repo, "host": host, "url": f"https://{host}/{repo}/pulls",
            "branch": branch, "main": main[:7], "prs": prs, "error": None}


def github():
    configs = repos_config()
    with ThreadPoolExecutor(max_workers=12) as pool, ThreadPoolExecutor(max_workers=len(configs) or 1) as outer:
        futures = [(config, outer.submit(repo_data, config, pool)) for config in configs]
        repos = []
        for config, future in futures:
            try:
                repos.append(future.result())
            except Exception as failure:                 # one repo failing must not hide the others
                repos.append({"name": config["name"], "repo": config["repo"], "host": config["host"],
                              "branch": None, "main": None,
                              "url": f"https://{config['host']}/{config['repo']}/pulls",
                              "prs": [], "error": str(failure)[:200]})
    return {"repos": repos, "fetchedAt": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}


def unblocked():
    try:
        with open(UNBLOCKED) as held:
            return json.load(held)
    except (OSError, ValueError):
        return {}


def unblock(name, number):
    """Dismisses every standing change request of ours on one PR. Returns (ok, message)."""
    config = next((c for c in repos_config() if c["name"] == name), None)
    if config is None or not isinstance(number, int):
        return False, "unknown repo or PR"
    repo, host = config["repo"], config["host"]
    head = gh(host, "pr", "view", str(number), "-R", repo, "--json", "headRefOid")["headRefOid"]
    requests = [r for r in gh(host, "api", f"repos/{repo}/pulls/{number}/reviews?per_page=100") or []
                if r["user"]["login"] == config["me"] and r["state"] == "CHANGES_REQUESTED"]
    if not requests:
        return False, f"{name} PR {number}: nothing to unblock"
    ids = [r["id"] for r in requests]
    if DRY_RUN:
        return True, f"{name} PR {number}: would dismiss {', '.join(map(str, ids))} (dry run)"
    stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    failures = []
    for review_id in ids:
        try:
            gh(host, "api", "-X", "PUT", f"repos/{repo}/pulls/{number}/reviews/{review_id}/dismissals",
               "-f", "event=DISMISS", "-f", f"message=unblocked from the dashboard {stamp}")
        except RuntimeError as failure:
            failures.append(f"{review_id}: {failure}")
    with open(UNBLOCKED + ".lock", "w") as held_lock:
        fcntl.flock(held_lock, fcntl.LOCK_EX)             # the watcher clears entries in this file too
        held = unblocked()
        held[f"{name}#{number}"] = head
        with open(UNBLOCKED + ".tmp", "w") as out:
            json.dump(held, out, indent=1, sort_keys=True)
        os.replace(UNBLOCKED + ".tmp", UNBLOCKED)
    with open(os.path.join(WATCH_DIR, "actions.log"), "a") as log:
        log.write(f"{stamp} {name} PR {number}: unblocked from the dashboard\n")
    cache["at"] = 0.0                                     # show the new state on the next refresh
    if failures:
        return False, f"{name} PR {number}: some dismissals failed: " + "; ".join(failures)[:200]
    return True, f"{name} PR {number} unblocked"


def tail(name, source, count=80):
    try:
        with open(os.path.join(WATCH_DIR, name)) as log:
            lines = [line.rstrip("\n") for line in log if line.strip()][-count:]
    except OSError:
        return []
    items = []
    for line in lines:
        stamp, _, text = line.partition(" ")
        items.append({"at": stamp, "text": text, "source": source})
    return items


def refresh():
    """Fetches GitHub data once; only one fetch runs at a time."""
    if not refreshing.acquire(blocking=False):
        return
    try:
        try:
            data, error = github(), None
        except Exception as failure:                     # keep the last good data, show the error
            data, error = None, str(failure)
        with cache_lock:
            if data is not None:
                cache["data"] = data
            cache["error"] = error
            cache["at"] = time.time()
    finally:
        refreshing.release()


def status(fresh=False):
    """Answers at once from the cache; a stale cache is refreshed in the background. `fresh` waits."""
    if fresh:
        refresh()
    elif time.time() - cache["at"] > CACHE_SECONDS:
        threading.Thread(target=refresh, daemon=True).start()
    with cache_lock:
        data = dict(cache["data"] or {"repos": [], "fetchedAt": None})
        data["error"] = cache.get("error")
        data["loading"] = cache["data"] is None
    config = prwatch.load()                               # switches change config.json while the server runs
    by_name = {repo["name"]: repo for repo in config["repos"]}
    done_today = prwatch.auto_today(config)
    repos = []
    for repo in data["repos"]:
        entry = by_name.get(repo["name"], {})
        prs = [dict(pr, review=decision(config, entry, pr, done_today)) for pr in repo.get("prs", [])]
        repos.append(dict(repo, prs=prs, blocker=bool(entry.get("blocker", False)),
                          autoReview=bool(entry.get("auto_review", True))))
    data["repos"] = repos
    settings = config["auto_review"]
    data["autoReview"] = {"enabled": bool(settings.get("enabled", True)), "maxLines": settings.get("max_lines"),
                          "maxPerDay": settings.get("max_per_day"), "today": done_today}
    timeline = tail("events.log", "event") + tail("actions.log", "action")
    timeline.sort(key=lambda item: item["at"], reverse=True)
    data.update({"title": SETTINGS["title"], "watcher": watcher(), "timeline": timeline[:80],
                 "now": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "update": update_info()})
    return data


def decision(config, entry, pr, done_today):
    """What automatic review would do for this PR's next event: {"auto": bool, "text": "auto" | "notify only (…)"}."""
    if not entry:
        return {"auto": False, "text": "notify only (repo not configured)"}
    auto, text = prwatch.review_decision(config, entry, pr.get("lines"), done_today)
    return {"auto": auto, "text": text}


def update_info():
    """This repo's version and what an update would bring (local git only; the watcher does the fetching)."""
    try:
        return update.status(prwatch.load())
    except Exception as failure:                          # e.g. not a git checkout: no badge, no button
        return {"error": str(failure)[:200]}


def restart_after_update():
    """Stops this server and starts the updated one on the same port and token (the page keeps its URL)."""
    port = SERVER.server_address[1]
    RESTART["requested"].set()

    def hand_over():
        time.sleep(0.5)                                   # let the answer reach the page first
        SERVER.shutdown()
        SERVER.server_close()
        env = dict(os.environ, PR_WATCH_DASH_PORT=str(port), PR_WATCH_DASH_TOKEN=TOKEN)
        with open(os.path.join(WATCH_DIR, "dashboard.out"), "a") as out:
            subprocess.Popen([sys.executable, os.path.join(HERE, "server.py")], env=env, stdout=out, stderr=out,
                             stdin=subprocess.DEVNULL, start_new_session=True, cwd=os.path.dirname(HERE))
        RESTART["handed_over"].set()

    threading.Thread(target=hand_over, daemon=True).start()


LABEL_OK = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]*$")
HOST_OK = re.compile(r"^[A-Za-z0-9.-]+(:[0-9]+)?$")
REPO_OK = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")
NAME_OK = re.compile(r"^[A-Za-z0-9_-]+$")
BRANCH_OK = re.compile(r"^[A-Za-z0-9._/-]+$")


def creatable(path):
    """True when the folder exists or its nearest existing parent is writable."""
    path = os.path.expanduser(path)
    while path and not os.path.exists(path):
        path = os.path.dirname(path)
    return bool(path) and os.path.isdir(path) and os.access(path, os.W_OK)


def readable(host, repo):
    try:
        prwatch.gh(host, "api", f"repos/{repo}", "--jq", "{n: .full_name}", timeout=20)
        return None
    except Exception as failure:                          # gh not logged in, no access, no such repo
        return str(failure)[:160]


def validate(raw):
    """Returns (errors {field: message}, cleaned config). Field names match the Settings form."""
    errors, clean = {}, dict(raw)
    def text(key, required=True):
        value = str(raw.get(key, "") or "").strip()
        if required and not value:
            errors[key] = "required"
        clean[key] = value
        return value
    text("title")
    host = text("github_host")
    if host and not HOST_OK.match(host):
        errors["github_host"] = "a host name, e.g. github.com"
    text("me")
    label = text("label")
    if label and not LABEL_OK.match(label):
        errors["label"] = "letters, digits, dots, dashes only"
    try:
        interval = int(raw.get("check_interval", 60))
        if interval < 30:
            errors["check_interval"] = "at least 30 seconds"
        clean["check_interval"] = interval
    except (TypeError, ValueError):
        errors["check_interval"] = "a number of seconds"
    clean["notifications"] = bool(raw.get("notifications", True))
    for key in ("state_dir", "tickets_dir"):
        value = text(key, required=key == "state_dir")
        if value and not creatable(value):
            errors[key] = "cannot be created here"
    site = text("jira_site", required=False)
    if site and not site.startswith("https://"):
        errors["jira_site"] = "starts with https://"
    refs = raw.get("reference_repos") or []
    if isinstance(refs, str):
        refs = [line.strip() for line in refs.splitlines() if line.strip()]
    missing = [path for path in refs if not os.path.isdir(os.path.expanduser(path))]
    if missing:
        errors["reference_repos"] = "not found: " + ", ".join(missing)
    clean["reference_repos"] = refs
    review = raw.get("auto_review") if isinstance(raw.get("auto_review"), dict) else {}
    cleaned_review = {"enabled": bool(review.get("enabled", True))}
    for key in ("max_lines", "max_per_day"):
        value = review.get(key)
        if value in (None, "", 0):
            cleaned_review[key] = None
            continue
        try:
            value = int(value)
            if value < 1:
                raise ValueError
            cleaned_review[key] = value
        except (TypeError, ValueError):
            errors[f"auto_review.{key}"] = "a whole number of 1 or more, or empty for no limit"
    clean["auto_review"] = cleaned_review
    try:
        every = int(raw.get("update_check_interval", 1800))
        if every < 0 or 0 < every < 300:
            errors["update_check_interval"] = "0 (off) or at least 300 seconds"
        clean["update_check_interval"] = every
    except (TypeError, ValueError):
        errors["update_check_interval"] = "a number of seconds"
    branch = text("update_branch", required=False)
    if branch:
        if not BRANCH_OK.match(branch):
            errors["update_branch"] = "a branch name, e.g. main or origin/main"
        else:
            try:
                _, _, ref = update.upstream(dict(clean, update_branch=branch))
                update.git("rev-parse", "--verify", f"{ref}^{{commit}}")
            except Exception:
                errors["update_branch"] = "no such branch here yet (leave empty for the current branch's upstream)"
    repos, names = [], set()
    for index, entry in enumerate(raw.get("repos") or []):
        repo = str(entry.get("repo", "")).strip()
        name = str(entry.get("name", "") or repo.split("/")[-1]).strip()
        repo_host = str(entry.get("host", "") or "").strip()
        field = f"repos.{index}"
        if not REPO_OK.match(repo):
            errors[field] = "owner/name"
        elif not NAME_OK.match(name) or name in names:
            errors[field] = "short name must be unique, letters/digits/dashes"
        elif repo_host and not HOST_OK.match(repo_host):
            errors[field] = "host must be a host name"
        names.add(name)
        cleaned = {"repo": repo, "name": name, "blocker": bool(entry.get("blocker", True))}
        if entry.get("auto_review") is False:                 # on is the default and is not written
            cleaned["auto_review"] = False
        if repo_host and repo_host != host:
            cleaned["host"] = repo_host
        if str(entry.get("me", "") or "").strip() and entry["me"].strip() != clean.get("me"):
            cleaned["me"] = entry["me"].strip()
        repos.append(cleaned)
    if not repos:
        errors["repos"] = "add at least one repo"
    clean["repos"] = repos
    if not errors:                                        # only ask GitHub once the shape is right
        with ThreadPoolExecutor(max_workers=8) as pool:
            checks = {f"repos.{i}": pool.submit(readable, r.get("host") or host, r["repo"]) for i, r in enumerate(repos)}
        for field, future in checks.items():
            problem = future.result()
            if problem:
                errors[field] = "not readable with gh: " + problem
    return errors, clean


def reload_agent(old_label, config):
    """Rewrites the plist for `config` and reloads the LaunchAgent. Returns what it did."""
    domain = f"gui/{os.getuid()}"
    agents = os.path.join(HOME, "Library", "LaunchAgents")
    plist = os.path.join(agents, config["label"] + ".plist")
    if DRY_RUN:
        return [f"would rewrite {plist} and reload {config['label']}"]
    subprocess.run(["launchctl", "bootout", f"{domain}/{old_label}"], capture_output=True)
    if old_label != config["label"]:
        try:
            os.remove(os.path.join(agents, old_label + ".plist"))
        except OSError:
            pass
    with open(plist + ".tmp", "w") as out:
        out.write(prwatch.render_plist(config))
    os.replace(plist + ".tmp", plist)
    loaded = subprocess.run(["launchctl", "bootstrap", domain, plist], capture_output=True, text=True)
    if loaded.returncode != 0:
        raise RuntimeError("launchctl bootstrap failed: " + loaded.stderr.strip()[:160])
    return [f"watcher reloaded ({config['label']}, every {config['check_interval']} s)"]


def apply_config(raw, check_only):
    global SETTINGS, LABEL, WATCH_DIR, PLIST, RUNFILE, UNBLOCKED
    errors, clean = validate(raw)
    if errors or check_only:
        return {"ok": not errors, "errors": errors, "config": clean}
    old = SETTINGS
    if DRY_RUN:
        return {"ok": True, "errors": {}, "config": clean, "applied": ["dry run: nothing written"]}
    prwatch.save_config(clean, backup=True)
    SETTINGS = prwatch.load()
    applied = ["config.json saved (previous version: config.json.bak)"]
    if SETTINGS["label"] != old["label"] or int(SETTINGS["check_interval"]) != int(old["check_interval"]):
        applied += reload_agent(old["label"], SETTINGS)
    LABEL, WATCH_DIR = SETTINGS["label"], SETTINGS["state_dir"]
    PLIST = os.path.join(HOME, "Library", "LaunchAgents", LABEL + ".plist")
    UNBLOCKED = os.path.join(WATCH_DIR, "unblocked.json")
    os.makedirs(WATCH_DIR, exist_ok=True)
    cache["at"] = 0.0
    return {"ok": True, "errors": {}, "config": prwatch.read_raw(), "applied": applied}


def rollback_config():
    backup = prwatch.config_path() + ".bak"
    if not os.path.exists(backup):
        return {"ok": False, "message": "no previous version to restore"}
    with open(backup) as source:
        previous = json.load(source)
    result = apply_config(previous, check_only=False)
    result["message"] = "previous config restored" if result["ok"] else "the previous config no longer validates"
    return result


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def authorised(self):
        query = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
        if query.get("t", [""])[0] != TOKEN:
            self.send(403, {"error": "forbidden"})
            return False
        global last_request
        last_request = time.time()
        return True

    def send(self, code, body, kind="application/json"):
        payload = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy",
                         "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; "
                         "connect-src 'self'; img-src data:")
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        if not self.authorised():
            return
        path = urllib.parse.urlparse(self.path).path
        if path in ("/", "/index.html"):
            with open(os.path.join(HERE, "index.html"), encoding="utf-8") as page:
                html = page.read().replace("{{TITLE}}", escape(SETTINGS["title"]))
            self.send(200, html.encode(), "text/html; charset=utf-8")
        elif path == "/api/status":
            self.send(200, status())
        elif path == "/api/config":
            self.send(200, {"config": prwatch.read_raw(), "path": prwatch.config_path(),
                            "hasBackup": os.path.exists(prwatch.config_path() + ".bak")})
        else:
            self.send(404, {"error": "not found"})

    def body(self):
        length = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(length) or b"{}")

    def do_POST(self):
        if not self.authorised():
            return
        path = urllib.parse.urlparse(self.path).path
        if path in ("/api/config", "/api/config/rollback"):
            try:
                if path == "/api/config":
                    request = self.body()
                    result = apply_config(request.get("config") or {}, bool(request.get("check")))
                else:
                    result = rollback_config()
            except Exception as failure:
                result = {"ok": False, "errors": {"_": str(failure)[:200]}}
            self.send(200 if result.get("ok") else 400, result)
            return
        if path == "/api/update/check":
            try:
                info = update.check(prwatch.load(), write=not DRY_RUN)
                ok, message = not info.get("error"), info.get("error") or (
                    f"{info.get('behind')} change(s) available" if info.get("behind") else "up to date")
            except Exception as failure:
                ok, message = False, f"check failed: {str(failure)[:200]}"
            self.send(200 if ok else 500, {"ok": ok, "message": message, "update": update_info()})
            return
        if path == "/api/update":
            try:
                result = update.apply(prwatch.load())
            except Exception as failure:
                result = {"ok": False, "message": f"update failed: {str(failure)[:200]}"}
            result["restarting"] = bool(result.get("updated")) and SERVER is not None
            self.send(200 if result.get("ok") else 409, result)
            if result["restarting"]:
                restart_after_update()
            return
        if urllib.parse.urlparse(self.path).path == "/api/unblock":
            try:
                length = int(self.headers.get("Content-Length") or 0)
                request = json.loads(self.rfile.read(length) or b"{}")
                ok, message = unblock(request.get("repo"), request.get("pr"))
            except Exception as failure:
                ok, message = False, f"unblock failed: {str(failure)[:200]}"
            self.send(200 if ok else 500, {"ok": ok, "message": message, "status": status(fresh=ok)})
            return
        if urllib.parse.urlparse(self.path).path != "/api/action":
            self.send(404, {"error": "not found"})
            return
        try:
            length = int(self.headers.get("Content-Length") or 0)
            request = json.loads(self.rfile.read(length) or b"{}")
            action, repo = request.get("action"), request.get("repo")
        except ValueError:
            action, repo = None, None
        if action in REPO_ACTIONS and repo in {config["name"] for config in repos_config()}:
            command = [CTL, REPO_ACTIONS[action], repo]
        elif action in ACTIONS:
            command = [CTL, ACTIONS[action]]
        else:
            self.send(400, {"error": "unknown action"})
            return
        result = subprocess.run(command, capture_output=True, text=True, timeout=60)
        message = (result.stdout.strip() or result.stderr.strip() or action).splitlines()[-1]
        if action == "run":
            time.sleep(3)                                # let the check start before reading the status
        self.send(200 if result.returncode == 0 else 500,
                  {"ok": result.returncode == 0, "message": message, "status": status(fresh=action == "run")})


def running_dashboard():
    try:
        with open(RUNFILE) as run:
            info = json.load(run)
        os.kill(info["pid"], 0)
        status_url = info["url"].replace("/?t=", "/api/status?t=")
        with urllib.request.urlopen(status_url, timeout=30) as answer:
            if answer.status == 200:
                return info["url"]
    except Exception:
        return None
    return None


def bind(port):
    """The handed-over port can take a moment to free up after the old server closes it."""
    for attempt in range(40):
        try:
            return ThreadingHTTPServer(("127.0.0.1", port), Handler)
        except OSError:
            if not port or attempt == 39:
                raise
            time.sleep(0.25)


def main():
    global SERVER
    opening = "--open" in sys.argv and not HANDOVER_PORT
    existing = None if HANDOVER_PORT else running_dashboard()
    if existing:
        if opening:
            subprocess.run(["open", existing])
        else:
            print(existing)
        return
    os.makedirs(WATCH_DIR, exist_ok=True)
    server = SERVER = bind(HANDOVER_PORT)
    url = f"http://127.0.0.1:{server.server_address[1]}/?t={TOKEN}"
    with open(RUNFILE, "w") as run:
        json.dump({"pid": os.getpid(), "url": url}, run)
    os.chmod(RUNFILE, 0o600)                             # the URL carries the token

    def idle_stop():
        while time.time() - last_request < IDLE_SECONDS:
            time.sleep(15)
        server.shutdown()

    threading.Thread(target=idle_stop, daemon=True).start()
    threading.Thread(target=refresh, daemon=True).start()   # warm the cache while the browser opens
    signal.signal(signal.SIGTERM, lambda *_: threading.Thread(target=server.shutdown).start())
    if opening:
        subprocess.run(["open", url])
    elif not HANDOVER_PORT:
        print(url, flush=True)                           # not logged with --open: the URL carries the token
    try:
        server.serve_forever()
        if RESTART["requested"].is_set():
            RESTART["handed_over"].wait(timeout=15)      # do not exit before the new server is started
    finally:
        try:
            with open(RUNFILE) as run:
                if json.load(run).get("pid") == os.getpid():
                    os.remove(RUNFILE)
        except (OSError, ValueError):
            pass


if __name__ == "__main__":
    main()
