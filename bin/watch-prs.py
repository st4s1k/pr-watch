#!/usr/bin/env python3
"""Tells which open PRs need a review pass, so a scheduled run only works when something changed.

Usage:
    watch-prs.py check [<repo>]               one line per PR that needs a pass, smallest first.
                                              With <repo> (short name or owner/repo): "PR 12 (40 lines): reason".
                                              Without: every configured repo, lines prefixed with its name.
    watch-prs.py mark <repo> <pr> <head>      record that a pass on <pr> at that head finished.
                                              Give the head the pass read, not the current one: a push
                                              that landed mid-pass must still show up.

A PR needs a pass when, compared with the last mark:
  - it is open, not a draft, not the reviewer's own ("me" in config.json), and has never been marked;
  - its head moved (a push);
  - someone other than the reviewer commented, replied or reviewed since the mark;
  - the default branch moved while the reviewer's latest review on it is an approval (the checks
    behind the approval no longer ran on the latest default branch).
Prints nothing when nothing changed. Closed and merged PRs are dropped from the state file.
With PR_WATCH_COUNT=1, `check <repo>` also prints "# open <n>" last: the open PRs that are not the
reviewer's own (the watcher reads it for its health file).
State: <state_dir>/review/<name>.json.
"""
import fcntl
import json
import os
import sys
from datetime import datetime, timezone

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402


def load(path):
    try:
        with open(path) as state:
            return json.load(state)
    except (OSError, ValueError):
        return {}


class locked:
    """Serialises every read-modify-write of a state file. `check` runs under launchd every minute
    while a review session marks PRs; without the lock a check that loaded the file before a mark
    saved it again after, and the mark was lost."""

    def __init__(self, path):
        self.lock_path = path + ".lock"

    def __enter__(self):
        os.makedirs(os.path.dirname(os.path.abspath(self.lock_path)), exist_ok=True)
        self.handle = open(self.lock_path, "w")
        fcntl.flock(self.handle, fcntl.LOCK_EX)
        return self

    def __exit__(self, *exc):
        fcntl.flock(self.handle, fcntl.LOCK_UN)
        self.handle.close()


def save(path, state):
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path + ".tmp", "w") as out:
        json.dump(state, out, indent=1, sort_keys=True)
    os.replace(path + ".tmp", path)


def default_branch(repo):
    return prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}", "--jq", "{branch: .default_branch}")["branch"]


def branch_sha(repo, branch=None):
    branch = branch or default_branch(repo)
    return prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/branches/{branch}",
                      "--jq", "{sha: .commit.sha}")["sha"]


def others_since(repo, number, since):
    """Names of people other than the reviewer who commented, replied or reviewed after `since`."""
    who = set()
    for path in (f"repos/{repo['repo']}/issues/{number}/comments?since={since}&per_page=100",
                 f"repos/{repo['repo']}/pulls/{number}/comments?since={since}&per_page=100"):
        for comment in prwatch.gh(repo["host"], "api", path) or []:
            if comment["user"]["login"] != repo["me"] and comment["created_at"] > since:
                who.add(comment["user"]["login"])
    for review in prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100") or []:
        if review["user"]["login"] != repo["me"] and (review.get("submitted_at") or "") > since:
            who.add(review["user"]["login"])
    return sorted(who)


def my_latest_review(repo, number):
    mine = [r for r in prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100") or []
            if r["user"]["login"] == repo["me"] and r["state"] != "DISMISSED"]
    return mine[-1]["state"] if mine else None


def check(config, repo):
    """Lines for one repo, smallest PR first."""
    return check_with_count(config, repo)[0]


def check_with_count(config, repo):
    """(lines for one repo, smallest PR first; open PRs not by the reviewer)."""
    path = prwatch.review_state_file(config, repo)
    state = load(path)
    prs = prwatch.gh(repo["host"], "pr", "list", "-R", repo["repo"], "--state", "open", "--json",
                     "number,author,headRefOid,title,additions,deletions,isDraft") or []
    open_numbers = {str(pr["number"]) for pr in prs}
    with locked(path):                                # drop closed PRs; write only if something changed
        fresh = load(path)
        gone = [number for number in fresh if number not in open_numbers]
        for number in gone:
            del fresh[number]
        if gone:
            save(path, fresh)
    branch = default_branch(repo)
    latest = branch_sha(repo, branch)
    lines = []
    for pr in prs:
        number, size = str(pr["number"]), pr["additions"] + pr["deletions"]
        if pr["author"]["login"] == repo["me"] or pr["isDraft"]:
            continue
        seen = state.get(number)
        reason = None
        if seen is None:
            reason = f"new PR by {pr['author']['login']}: {pr['title']}"
        elif pr["headRefOid"] != seen["head"]:
            reason = f"pushed {seen['head'][:7]} -> {pr['headRefOid'][:7]}"
        else:
            who = others_since(repo, number, seen["at"])
            if who:
                reason = f"new replies or reviews from {', '.join(who)}"
            elif latest != seen.get("main") and my_latest_review(repo, number) == "APPROVED":
                reason = f"{branch} moved to {latest[:7]} after the approval"
        if reason:
            lines.append((size, f"PR {number} ({size} lines): {reason}"))
    others = sum(1 for pr in prs if pr["author"]["login"] != repo["me"])
    return [line for _, line in sorted(lines)], others


def mark(config, repo, number, head):
    path = prwatch.review_state_file(config, repo)
    with locked(path):
        state = load(path)
        state[str(number)] = {"head": head, "main": branch_sha(repo),
                              "at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
        save(path, state)
    print(f"marked {repo['name']} PR {number} at {head[:7]}")


def main():
    if len(sys.argv) < 2 or sys.argv[1] not in ("check", "mark"):
        sys.exit(__doc__)
    config = prwatch.load()
    if sys.argv[1] == "check":
        if len(sys.argv) > 2:
            lines, count = check_with_count(config, prwatch.find_repo(config, sys.argv[2]))
            for line in lines:
                print(line)
            if os.environ.get("PR_WATCH_COUNT") == "1":
                print(f"# open {count}")
        else:
            for repo in config["repos"]:
                for line in check(config, repo):
                    print(f"{repo['name']} {line}")
    else:
        if len(sys.argv) != 5:
            sys.exit("usage: watch-prs.py mark <repo> <pr> <head>")
        mark(config, prwatch.find_repo(config, sys.argv[2]), sys.argv[3], sys.argv[4])


if __name__ == "__main__":
    main()
