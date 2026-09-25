#!/usr/bin/env python3
"""Shared config for every pr-watch script.

The config file is $PR_WATCH_CONFIG, or config.json next to this repo's bin/ folder.

As a command (used by the shell scripts):
    prwatch.py get <key>                 print a top-level value (paths expanded; a list of plain values
                                         prints one per line; repo_dir = this repo)
    prwatch.py services                  the repo part of every watched repo (owner/<this>), one per line
    prwatch.py repos                     one line per repo: <name> <host> <owner/repo> <blocker on|off>
    prwatch.py set-blocker <name> <true|false>
    prwatch.py set-auto-review <true|false> [<name>]   automatic review on/off: everywhere, or for one repo
    prwatch.py auto-review               one line on automatic review: on/off, limits, today's count
    prwatch.py hosts                     every GitHub host the config uses, one per line

Automatic review ("auto_review" in config.json, per-repo "auto_review": false to exclude a repo) decides
for each new event whether a coding-agent session should start a review pass ("auto") or only tell
you ("notify only (<reason>)"): off, repo off, over max_lines, or max_per_day reached. The "auto"
decisions are counted per local day in <state_dir>/review-count.json.
"""
import fcntl
import json
import os
import re
import subprocess
import sys
from datetime import date, timedelta

REPO_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULTS = {
    "title": "PR watch",
    "github_host": "github.com",
    "me": "",
    "state_dir": "~/.pr-watch",
    "check_interval": 60,
    "notifications": True,
    "label": "local.pr-watch",
    "jira_site": "",
    "jira_team": "",
    "tickets_dir": "~/tickets",
    "reference_repos": [],
    "update_check_interval": 1800,
    "update_branch": "",
    "auto_review": {},
    "repos": [],
}
AUTO_DEFAULTS = {"enabled": True, "max_lines": None, "max_per_day": None}
LINES = re.compile(r"\((\d+) lines?\)")
PATH_KEYS = ("state_dir", "tickets_dir")


def config_path():
    return os.path.expanduser(os.environ.get("PR_WATCH_CONFIG") or os.path.join(REPO_DIR, "config.json"))


def load():
    path = config_path()
    try:
        with open(path) as source:
            raw = json.load(source)
    except OSError:
        sys.exit(f"pr-watch: no config at {path}. Copy config.example.json to config.json and edit it.")
    config = dict(DEFAULTS, **raw)
    for key in PATH_KEYS:
        config[key] = os.path.expanduser(config[key])
    config["reference_repos"] = [os.path.expanduser(path) for path in config["reference_repos"]]
    config["auto_review"] = dict(AUTO_DEFAULTS, **(config.get("auto_review") or {}))
    config["repos"] = [repo_entry(config, entry) for entry in config["repos"]]
    return config


def repo_entry(config, entry):
    """A repo with every optional field filled from the top level."""
    owner_repo = entry["repo"]
    return {
        "repo": owner_repo,
        "name": entry.get("name") or owner_repo.split("/")[-1],
        "host": entry.get("host") or config["github_host"],
        "me": entry.get("me") or config["me"],
        "blocker": entry.get("blocker", True),
        "auto_review": entry.get("auto_review", True),
    }


def find_repo(config, key):
    """A repo by short name or owner/repo."""
    for repo in config["repos"]:
        if key in (repo["name"], repo["repo"], f"{repo['host']}/{repo['repo']}"):
            return repo
    sys.exit(f"pr-watch: unknown repo {key}; known: {', '.join(r['name'] for r in config['repos'])}")


def gh_env(host):
    env = dict(os.environ)
    env["GH_HOST"] = host
    return env


def gh(host, *args, payload=None, timeout=120):
    """Runs gh against one GitHub host and returns parsed JSON (or None for an empty answer)."""
    result = subprocess.run(["gh", *args], input=payload, capture_output=True, text=True,
                            env=gh_env(host), timeout=timeout)
    if result.returncode != 0:
        raise RuntimeError(f"gh {' '.join(args[:2])}: {result.stderr.strip()[:300]}")
    return json.loads(result.stdout) if result.stdout.strip() else None


def lines_in(text):
    """The PR size in an event line ("PR 47 (215 lines): pushed ..."), or None."""
    found = LINES.search(text or "")
    return int(found.group(1)) if found else None


def count_file(config):
    return os.path.join(config["state_dir"], "review-count.json")


def auto_today(config):
    """How many events got an automatic review today (local day)."""
    try:
        with open(count_file(config)) as counts:
            return int(json.load(counts).get(date.today().isoformat(), 0))
    except (OSError, ValueError):
        return 0


def count_auto(config):
    """Adds one automatic review to today's count (keeps a week)."""
    os.makedirs(config["state_dir"], exist_ok=True)
    path = count_file(config)
    with open(path + ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            with open(path) as current:
                counts = json.load(current)
        except (OSError, ValueError):
            counts = {}
        today = date.today().isoformat()
        counts[today] = int(counts.get(today, 0)) + 1
        week_ago = (date.today() - timedelta(days=7)).isoformat()
        counts = {day: n for day, n in counts.items() if day >= week_ago}
        with open(path + ".tmp", "w") as out:
            json.dump(counts, out, indent=1, sort_keys=True)
        os.replace(path + ".tmp", path)
    return counts[today]


def review_decision(config, repo, lines, done_today=None):
    """(auto, text) for one event: ("auto") or ("notify only (<reason>)"). Nothing is counted here."""
    settings = config["auto_review"]
    if not settings.get("enabled", True):
        return False, "notify only (off)"
    if not repo.get("auto_review", True):
        return False, "notify only (repo off)"
    max_lines = settings.get("max_lines")
    if max_lines and lines is not None and lines > int(max_lines):
        return False, f"notify only (over {int(max_lines)} lines)"
    max_per_day = settings.get("max_per_day")
    if max_per_day:
        done = auto_today(config) if done_today is None else done_today
        if done >= int(max_per_day):
            return False, f"notify only (daily limit {int(max_per_day)} reached)"
    return True, "auto"


def auto_review_line(config):
    settings = config["auto_review"]
    if not settings.get("enabled", True):
        return "Automatic review: off (events only notify you)"
    parts = ["Automatic review: on"]
    if settings.get("max_lines"):
        parts.append(f"PRs up to {int(settings['max_lines'])} lines")
    if settings.get("max_per_day"):
        parts.append(f"{auto_today(config)} / {int(settings['max_per_day'])} today")
    off = [repo["name"] for repo in config["repos"] if not repo.get("auto_review", True)]
    if off:
        parts.append("off in " + ", ".join(off))
    return " · ".join(parts)


def review_state_file(config, repo):
    return os.path.join(config["state_dir"], "review", f"{repo['name']}.json")


def save_config(raw, backup=False):
    """Writes config.json atomically; with backup, the previous version goes to config.json.bak first."""
    path = config_path()
    if backup and os.path.exists(path):
        with open(path) as current, open(path + ".bak.tmp", "w") as bak:
            bak.write(current.read())
        os.replace(path + ".bak.tmp", path + ".bak")
    with open(path + ".tmp", "w") as out:
        json.dump(raw, out, indent=2)
        out.write("\n")
    os.replace(path + ".tmp", path)


def read_raw():
    with open(config_path()) as source:
        return json.load(source)


def render_plist(config, repo_dir=REPO_DIR):
    """The LaunchAgent plist for this config (same template install.sh uses)."""
    gh_path = subprocess.run(["/bin/sh", "-c", "command -v gh"], capture_output=True, text=True,
                             env=dict(os.environ, PATH="/opt/homebrew/bin:/usr/local/bin:" + os.environ.get("PATH", ""))
                             ).stdout.strip() or "/opt/homebrew/bin/gh"
    values = {
        "__LABEL__": config["label"], "__REPO_DIR__": repo_dir, "__INTERVAL__": str(int(config["check_interval"])),
        "__PATH__": f"{os.path.dirname(gh_path)}:/usr/bin:/bin:/usr/sbin:/sbin", "__HOME__": os.path.expanduser("~"),
        "__USER__": os.environ.get("USER") or os.getlogin(), "__CONFIG__": config_path(),
        "__STATE_DIR__": config["state_dir"],
    }
    with open(os.path.join(repo_dir, "launchd", "pr-watch.plist.template")) as template:
        text = template.read()
    for key, value in values.items():
        text = text.replace(key, value)
    return text


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    action = sys.argv[1]
    config = load()
    if action == "get":
        key = sys.argv[2]
        value = REPO_DIR if key == "repo_dir" else config[key]
        if isinstance(value, list) and all(isinstance(item, str) for item in value):
            for item in value:
                print(item)
        else:
            print(json.dumps(value) if isinstance(value, (list, dict, bool)) else value)
    elif action == "services":
        for repo in config["repos"]:
            print(repo["repo"].split("/")[-1])
    elif action == "repos":
        for repo in config["repos"]:
            print(repo["name"], repo["host"], repo["repo"], "on" if repo["blocker"] else "off")
    elif action == "auto-review":
        print(auto_review_line(config))
    elif action == "set-auto-review":
        value = sys.argv[2] == "true"
        raw = read_raw()
        if len(sys.argv) > 3:
            name = sys.argv[3]
            hits = [r for r in raw["repos"] if r.get("name") == name or r["repo"] == name]
            if not hits:
                sys.exit(f"unknown repo {name}")
            if value:
                hits[0].pop("auto_review", None)          # on is the default
            else:
                hits[0]["auto_review"] = False
            save_config(raw)
            print(f"Automatic review {'on' if value else 'off'} for {name}")
        else:
            raw["auto_review"] = dict(raw.get("auto_review") or {}, enabled=value)
            save_config(raw)
            print(f"Automatic review {'on' if value else 'off'}")
    elif action == "hosts":
        for host in sorted({repo["host"] for repo in config["repos"]} | {config["github_host"]}):
            print(host)
    elif action == "set-blocker":
        name, value = sys.argv[2], sys.argv[3] == "true"
        with open(config_path()) as source:
            raw = json.load(source)
        hits = [r for r in raw["repos"] if r.get("name") == name or r["repo"] == name]
        if not hits:
            sys.exit(f"unknown repo {name}")
        hits[0]["blocker"] = value
        save_config(raw)
        print(f"Rebase blocker {'on' if value else 'off'} for {name}")
    else:
        sys.exit(f"unknown action {action}")


if __name__ == "__main__":
    main()
