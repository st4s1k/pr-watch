#!/usr/bin/env python3
"""The watcher: one cycle per call, started every check_interval seconds by a LaunchAgent.

Usage:
    pr-watchd.py                              one cycle over every repo in config.json
    DRY_RUN=1 pr-watchd.py                    print what it would do; post, log, notify and write nothing
    DRY_RUN=1 FORCE_BLOCK=1 pr-watchd.py      same, with every repo's blocker on

Each cycle, for every repo, for every open PR into the default branch that is not the reviewer's own
("me") and not a draft:

1. Watch. `watch-prs.py check <repo>` lists the PRs that need a review pass (new, pushed, answered, the
   default branch moved after an approval). A line not reported before goes to events.log, prefixed with
   the repo's short name ("api PR 47 ..."), and to a macOS notification. The first time a repo is
   watched, its PRs are logged one by one but notified once, as a count.
2. Block (repo "blocker": true, and no global .pr-watchd.no-block flag). The rule: request changes
   whenever the checks did not run against the latest default branch. If the PR conflicts with it, or
   its latest pull_request run was based on an older commit, post a REQUEST_CHANGES saying so — unless
   one of ours already says it and still blocks. GitHub counts only a reviewer's latest review: an
   APPROVED or DISMISSED review of ours after that request cancels its block, so the old request is
   dismissed ("replaced by the request below (same reason)") and a fresh one posted. Once a run is based
   on the latest commit and the PR merges clean, those requests are dismissed. A PR with a live
   "reviewing" lock of ours is left to that review.

A PR unblocked from the dashboard is listed in <state_dir>/unblocked.json with its head at that moment;
it is not blocked again until a new push, which clears the entry.

Flags in <state_dir>, toggled by pr-watch-ctl.sh: .pr-watchd.no-block (no blocking in any repo),
.pr-watchd.no-notify (no notifications; events are still logged). Each cycle writes its start time to
.pr-watchd.last (launchd counts the interval from the start) and holds .pr-watchd.lock while it runs.
Plain gh calls only.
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

REBASE_ASK = re.compile(r"^(Checks ran against \S+@|The branch conflicts with \S+ )")
dry_run = os.environ.get("DRY_RUN") == "1"
force_block = dry_run and os.environ.get("FORCE_BLOCK") == "1"
CONFIG = {}
STATE = "."
UNBLOCKED = {}                                         # "<name>#<pr>" -> head, from unblocked.json
CLEARED = {}                                           # entries a new push made obsolete this cycle


def now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def append(name, line):
    with open(os.path.join(STATE, name), "a") as out:
        out.write(f"{now()} {line}\n")


def notify(text):
    if not CONFIG.get("notifications", True) or os.path.exists(os.path.join(STATE, ".pr-watchd.no-notify")):
        return
    if dry_run:
        print(f"NOTIFY {text}")
        return
    script = f"display notification {json.dumps(text)} with title {json.dumps(CONFIG['title'])}"
    subprocess.run(["osascript", "-e", script], capture_output=True)


def watch(repo, reported):
    """Reports each new line of `watch-prs.py check <repo>` once. Returns the repo's current lines."""
    out = subprocess.run([sys.executable, os.path.join(HERE, "watch-prs.py"), "check", repo["name"]],
                         capture_output=True, text=True, check=True).stdout
    current = [line for line in out.splitlines() if line.strip()]
    first_time = repo["name"] not in reported
    seen = set(reported.get(repo["name"], []))
    fresh = [line for line in current if line not in seen]
    for line in fresh:
        if dry_run:
            print(f"EVENT {repo['name']} {line}")
        else:
            append("events.log", f"{repo['name']} {line}")
        if not first_time:
            notify(f"{repo['name']} {line}")
    if first_time and fresh:
        notify(f"{repo['name']}: {len(fresh)} open PR{'s' if len(fresh) > 1 else ''} to review")
    return current


def block(repo, branch):
    host, me = repo["host"], repo["me"]
    head_of_branch = prwatch.gh(host, "api", f"repos/{repo['repo']}/branches/{branch}", "--jq", "{sha: .commit.sha}")["sha"]
    prs = prwatch.gh(host, "pr", "list", "-R", repo["repo"], "--state", "open", "--json",
                     "number,author,isDraft,baseRefName,headRefOid,mergeable") or []
    for pr in prs:
        if pr["author"]["login"] == me or pr["isDraft"] or pr["baseRefName"] != branch:
            continue
        number, head = pr["number"], pr["headRefOid"]
        key = f"{repo['name']}#{number}"
        if key in UNBLOCKED:
            if UNBLOCKED[key] == head:
                explain(repo, number, "skipped: unblocked from the dashboard at this head")
                continue
            CLEARED[key] = UNBLOCKED[key]              # a new push: normal rules apply again
        reviews = sorted((r for r in prwatch.gh(host, "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100") or []
                          if r["user"]["login"] == me), key=lambda r: (r.get("submitted_at") or "", r["id"]))
        mine = [r for r in reviews if r["state"] == "CHANGES_REQUESTED"]
        # GitHub counts only a reviewer's latest review: an APPROVED or DISMISSED one after a request
        # cancels its block (a COMMENTED one does not). So "blocked" means our latest such review is a request.
        decisive = [r for r in reviews if r["state"] in ("APPROVED", "CHANGES_REQUESTED", "DISMISSED")]
        blocked = bool(decisive) and decisive[-1]["state"] == "CHANGES_REQUESTED"
        if any("reviewing" in (r.get("body") or "")[:80] for r in mine):
            explain(repo, number, "skipped: a review pass holds it (live lock)")
            continue
        asks = [r for r in mine if REBASE_ASK.match(r.get("body") or "")]
        runs = (prwatch.gh(host, "api", f"repos/{repo['repo']}/actions/runs?head_sha={head}&event=pull_request&per_page=20")
                or {}).get("workflow_runs", [])
        bases = [run["pull_requests"][0]["base"]["sha"] for run in runs if run.get("pull_requests")]
        base = bases[0] if bases else None             # newest run first
        latest = head_of_branch[:7]
        if pr["mergeable"] == "CONFLICTING":
            body = (f"The branch conflicts with {branch} (now {latest}), so no checks have run on {head[:7]}. "
                    f"Rebase on {branch} and push so they run.")
        elif base and base != head_of_branch:
            body = (f"Checks ran against {branch}@{base[:7]}; {branch} is now {latest}. "
                    f"Rebase on {branch} and push so they run again.")
        else:
            body = None
        if body and asks and blocked:
            explain(repo, number, f"already blocked: {asks[-1]['body'][:90]}")
        elif body and asks:                            # the old request no longer blocks: replace it
            for ask in asks:
                act(repo, f"PR {number}: dismiss {ask['id']} (a later review of ours cancelled its block)",
                    "api", "-X", "PUT", f"repos/{repo['repo']}/pulls/{number}/reviews/{ask['id']}/dismissals",
                    "-f", "event=DISMISS", "-f", "message=replaced by the request below (same reason)")
            asks = []
        elif not body:
            explain(repo, number, f"fine: CI on {branch}@{(base or 'none')[:7]}, latest {latest}, {pr['mergeable']}")
        if body and not asks:
            act(repo, f"PR {number}: request changes: {body}",
                "api", f"repos/{repo['repo']}/pulls/{number}/reviews", "--input", "-",
                payload=json.dumps({"event": "REQUEST_CHANGES", "body": body}))
            notify(f"{repo['name']} PR {number} blocked: rebase on {branch}")
        elif base == head_of_branch and pr["mergeable"] == "MERGEABLE":
            for ask in asks:
                act(repo, f"PR {number}: dismiss {ask['id']} (runs on {branch} {latest})",
                    "api", "-X", "PUT", f"repos/{repo['repo']}/pulls/{number}/reviews/{ask['id']}/dismissals",
                    "-f", "event=DISMISS",
                    "-f", f"message=rebased on {branch} {latest}; checks now run on the latest {branch}")


def explain(repo, number, why):
    if dry_run:
        print(f"CHECKED {repo['name']} PR {number}: {why}")


def act(repo, what, *args, payload=None):
    if dry_run:
        print(f"WOULD {repo['name']} {what}")
        return
    prwatch.gh(repo["host"], *args, payload=payload)
    append("actions.log", f"{repo['name']} {what}")


def failed(repo, step, failure):
    if dry_run:
        print(f"FAILED {repo['name']} {step}: {failure}")
    else:
        append("actions.log", f"{repo['name']} {step} failed: {failure}")


def load_unblocked():
    try:
        with open(os.path.join(STATE, "unblocked.json")) as held:
            return json.load(held)
    except (OSError, ValueError):
        return {}


def write_json(path, data):
    with open(path + ".tmp", "w") as out:
        json.dump(data, out, indent=1, sort_keys=True)
    os.replace(path + ".tmp", path)


def main():
    global CONFIG, STATE
    CONFIG = prwatch.load()
    STATE = CONFIG["state_dir"]
    os.makedirs(STATE, exist_ok=True)
    with open(os.path.join(STATE, ".pr-watchd.lock"), "w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return                                     # the previous cycle is still running
        if not dry_run:
            with open(os.path.join(STATE, ".pr-watchd.last"), "w") as last:
                last.write(now() + "\n")
        reported_file = os.path.join(STATE, ".reported.json")
        try:
            with open(reported_file) as reported_in:
                reported = json.load(reported_in)
        except (OSError, ValueError):
            reported = {}
        UNBLOCKED.update(load_unblocked())
        blocking_off = os.path.exists(os.path.join(STATE, ".pr-watchd.no-block"))
        if blocking_off and dry_run:
            print("SKIP block in every repo (.pr-watchd.no-block)")
        for repo in CONFIG["repos"]:                   # one failing repo must not stop the others
            try:
                reported[repo["name"]] = watch(repo, reported)
            except Exception as failure:
                failed(repo, "watch", failure)
            if (repo["blocker"] or force_block) and not blocking_off:
                try:
                    branch = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}", "--jq", "{b: .default_branch}")["b"]
                    block(repo, branch)
                except Exception as failure:
                    failed(repo, "block", failure)
        if CLEARED and not dry_run:
            with open(os.path.join(STATE, "unblocked.json.lock"), "w") as held_lock:
                fcntl.flock(held_lock, fcntl.LOCK_EX)  # the dashboard writes this file too
                held = load_unblocked()
                for key, head in CLEARED.items():
                    if held.get(key) == head:
                        del held[key]
                write_json(os.path.join(STATE, "unblocked.json"), held)
        if not dry_run:
            write_json(reported_file, reported)


if __name__ == "__main__":
    main()
