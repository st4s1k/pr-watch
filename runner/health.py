#!/usr/bin/python3
"""health.py: can the runners work? Green when all three answer: GitHub (gh logged in on pr-watch's host), Claude's
servers, and Claude Code's login. The runners start no Claude session while it is red, and go on by themselves once
it is green again (the maintainer, 2026-10-06: "if connection disappears assume it's paused", "when connection
reappears resume", "resumed automatically if healthcheck is green").

  health.py            check now, write health.json, print one line; exit 0 green, 1 red
  health.py --cached N use health.json when it is younger than N s, else check now

state/health.json: {"green", "at", "failing": [what did not answer], "red_since": when it went red (null while green)}.
"""
import concurrent.futures
import datetime
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402

REPO = os.path.join(os.path.expanduser("~"), "Workspace", "pr-watch")
STATE = paths.HEALTH


def run(*c, timeout):
    try:
        return subprocess.run(c, capture_output=True, text=True, timeout=timeout)
    except (OSError, subprocess.TimeoutExpired):
        return None


def github_host():
    url = (run("git", "-C", REPO, "remote", "get-url", "origin", timeout=5) or subprocess.CompletedProcess([], 1, "")).stdout.strip()
    host = url.split("@", 1)[-1].split("://", 1)[-1]                 # git@host:owner/repo, https://host/owner/repo
    return host.split(":", 1)[0].split("/", 1)[0] or "github.com"


def github():
    r = run("gh", "api", "user", "--hostname", github_host(), "--jq", ".login", timeout=20)
    return bool(r and r.returncode == 0 and r.stdout.strip())


def claude_servers():
    try:
        urllib.request.urlopen("https://api.anthropic.com/", timeout=10)
    except urllib.error.HTTPError:
        return True                                                   # it answered (a 404 is an answer)
    except Exception:
        return False
    return True


def claude_login():
    r = run("claude", "auth", "status", timeout=40)                  # slow at times: a slow answer is not "logged out"
    try:
        return bool(r and json.loads(r.stdout).get("loggedIn"))
    except ValueError:
        return False


CHECKS = {"GitHub": github, "Claude's servers": claude_servers, "Claude's login": claude_login}


def load():
    try:
        with open(STATE) as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def check():
    with concurrent.futures.ThreadPoolExecutor(len(CHECKS)) as pool:
        answers = {name: pool.submit(fn) for name, fn in CHECKS.items()}
        failing = [name for name, a in answers.items() if not a.result()]
    old, now = load(), datetime.datetime.now().strftime("%Y-%m-%dT%H:%M:%S")
    new = {"green": not failing, "at": now, "failing": failing,
           "red_since": None if not failing else (old.get("red_since") or now)}
    tmp = f"{STATE}.{os.getpid()}.tmp"                  # the health loop and a runner's own check may write at once
    with open(tmp, "w") as f:
        json.dump(new, f)
    os.replace(tmp, STATE)
    return new


def main():
    if len(sys.argv) > 2 and sys.argv[1] == "--cached":
        h = load()
        fresh = h.get("at") and time.time() - time.mktime(time.strptime(h["at"], "%Y-%m-%dT%H:%M:%S")) < float(sys.argv[2])
        h = h if fresh else check()
    else:
        h = check()
    print("green" if h["green"] else "red: " + ", ".join(h["failing"]) + " not answering since " + h["red_since"][11:16])
    return 0 if h["green"] else 1


if __name__ == "__main__":
    sys.exit(main())
