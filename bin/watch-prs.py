#!/usr/bin/env python3
"""Tells which open PRs need a review pass, so a scheduled run only works when something changed.

Usage:
    watch-prs.py check [<repo>]               one line per PR that needs a pass, smallest first.
                                              With <repo> (short name or owner/repo): "PR 12 (40 lines): reason".
                                              Without: every configured repo, lines prefixed with its name.
    watch-prs.py waiting                      the list a session reads: "PRs waiting for a review pass ...:" and
                                              then `check` over every repo; nothing when none waits. A repo that
                                              fails is left out. session-start.sh prints it, and so does
                                              watch-events.sh when a session takes the watch.
    watch-prs.py mark <repo> <pr> <head>      record that a pass on <pr> at that head finished.
                                              Give the head the pass read, not the current one: a push
                                              that landed mid-pass must still show up.
    watch-prs.py claim <repo> <pr> <head> <session>
                                              take the review pass of <pr> at <head> for <session> before the
                                              lock is posted. Exit 3 and the holder when another session holds a
                                              live claim on the same PR and head (claims expire after 2 h and are
                                              then taken over). One file per claim in <state_dir>/claims/.
    watch-prs.py release <repo> <pr> <session>
                                              drop the claims of <session> on <pr> at the end of the pass.
                                              Exit 3 and the holder when <session> does not hold it.
    watch-prs.py heartbeat <session> [<pid>]  take or keep the watch: exit 0 when <session> owns it (heartbeat
                                              refreshed; "took the watch: <session>" when it did not own a live
                                              watch before, else "watch owner: <session>"),
                                              3 and "another session is watching (<owner>)" when
                                              another session sent a heartbeat in the last 3 min. <pid>: the
                                              loop that keeps the heartbeat (bin/watch-events.sh passes its
                                              own; default the caller). <state_dir>/watch-owner.json {session,
                                              pid, heartbeat}.
    watch-prs.py owner <session>              the same answer, but writes nothing: exit 0 when the watch is
                                              free or held by <session>, 3 and the owner otherwise.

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
PR_WATCH_NOW=<ISO stamp, or a file holding one> fixes the clock of claim, heartbeat and owner (the tests).
"""
import fcntl
import json
import os
import re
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


WAITING = "PRs waiting for a review pass (one at a time, smallest first, in that repo's folder):"


def waiting(config):
    """`check` over every repo, each line prefixed with the repo's name; a repo that fails is left out."""
    lines = []
    for repo in config["repos"]:
        try:
            lines += [f"{repo['name']} {line}" for line in check(config, repo)]
        except Exception as failure:                      # gh down for one repo must not hide the others
            print(f"{repo['name']}: {failure}", file=sys.stderr)
    return lines


def mark(config, repo, number, head):
    path = prwatch.review_state_file(config, repo)
    with locked(path):
        state = load(path)
        state[str(number)] = {"head": head, "main": branch_sha(repo),
                              "at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
        save(path, state)
    print(f"marked {repo['name']} PR {number} at {head[:7]}")


REFUSED = 3                                           # exit code: another session holds it
SESSION_ID = re.compile(r"[A-Za-z0-9._-]{1,128}")


def claim(config, repo, number, head, session, now=None):
    """(True, the new claim, the expired claim it took over or None) or (False, the holder's claim, None).
    O_EXCL makes the file the claim; the folder lock makes taking over an expired one safe."""
    now = now or prwatch.clock()
    folder = prwatch.claims_dir(config)
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, prwatch.claim_file(repo["name"], number, head))
    mine = {"session": session, "repo": repo["name"], "pr": int(number), "head": head,
            "at": now.strftime(prwatch.STAMP), "pid": os.getppid()}
    taken = None
    with locked(folder):
        for name in os.listdir(folder):                   # drop expired claims of other PRs as we pass
            other = os.path.join(folder, name)
            if other != path and not prwatch.fresh(load(other), "at", prwatch.CLAIM_TTL, now):
                os.remove(other)
        for _ in range(3):
            try:
                handle = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o644)
            except FileExistsError:
                held = load(path)
                if held.get("session") != session and prwatch.fresh(held, "at", prwatch.CLAIM_TTL, now):
                    return False, held, None
                taken = held if held.get("session") != session else None
                os.remove(path)                           # expired (or ours again): take it over
                continue
            with os.fdopen(handle, "w") as out:
                json.dump(mine, out)
            return True, mine, taken
    raise SystemExit(f"could not write {path}")


def release(config, repo, number, session):
    """(True, number of claims dropped) or (False, the claim another session holds)."""
    folder = prwatch.claims_dir(config)
    prefix = f"{repo['name']}.{int(number)}."
    with locked(folder):
        try:
            names = [name for name in os.listdir(folder) if name.startswith(prefix)]
        except OSError:
            names = []
        held = [(os.path.join(folder, name), load(os.path.join(folder, name))) for name in names]
        mine = [path for path, found in held if found.get("session") == session]
        if not mine and held:
            return False, held[0][1]
        for path in mine:
            os.remove(path)
        return True, len(mine)


def heartbeat(config, session, pid=None, now=None):
    """(True, the owner file, took) when <session> owns the watch now, or (False, the live owner's file, False).
    took: <session> did not own a live watch before (first arm, a takeover, or its own heartbeat went silent)."""
    now = now or prwatch.clock()
    path = prwatch.owner_path(config)
    with locked(path):
        owner = load(path)
        live = prwatch.fresh(owner, "heartbeat", prwatch.OWNER_SILENCE, now)
        if owner.get("session") not in (None, session) and live:
            return False, owner, False
        mine = {"session": session, "pid": pid or os.getppid(), "heartbeat": now.strftime(prwatch.STAMP)}
        save(path, mine)
        return True, mine, not (owner.get("session") == session and live)


def session_arg(text):
    if not SESSION_ID.fullmatch(text):
        sys.exit(f"not a session id: {text!r}")
    return text


def pr_args(config, args):
    repo = prwatch.find_repo(config, args[0])
    if not args[1].isdigit():
        sys.exit(f"not a PR number: {args[1]!r}")
    return repo, int(args[1])


def claims_main(config, action, args):
    if action == "claim":
        if len(args) != 4:
            sys.exit("usage: watch-prs.py claim <repo> <pr> <head> <session>")
        repo, number = pr_args(config, args)
        if not re.fullmatch(r"[0-9a-fA-F]{7,40}", args[2]):
            sys.exit(f"not a commit: {args[2]!r}")
        done, found, taken = claim(config, repo, number, args[2], session_arg(args[3]))
        what = f"{repo['name']} PR {number} at {args[2][:7]}"
        if not done:
            print(f"refused: {what} is claimed by {found.get('session')} since {found.get('at')}")
            sys.exit(REFUSED)
        print(f"claimed {what} for {found['session']}"
              + (f" (took over the expired claim of {taken.get('session')})" if taken else ""))
    elif action == "release":
        if len(args) != 3:
            sys.exit("usage: watch-prs.py release <repo> <pr> <session>")
        repo, number = pr_args(config, args)
        done, found = release(config, repo, number, session_arg(args[2]))
        if not done:
            print(f"refused: {repo['name']} PR {number} is claimed by {found.get('session')}, not {args[2]}")
            sys.exit(REFUSED)
        print(f"released {repo['name']} PR {number}" if found else f"nothing to release on {repo['name']} PR {number}")
    else:                                                 # heartbeat takes the watch, owner only asks
        if not (len(args) == 1 or (action == "heartbeat" and len(args) == 2 and args[1].isdigit())):
            sys.exit("usage: watch-prs.py heartbeat <session> [<pid>] | owner <session>")
        session = session_arg(args[0])
        took = False
        if action == "heartbeat":
            done, owner, took = heartbeat(config, session, int(args[1]) if len(args) == 2 else None)
        else:
            owner = prwatch.watch_owner(config) or {}
            done = not owner.get("live") or owner.get("session") == session
        if not done:
            print(f"another session is watching ({owner['session']}) - do not arm")
            sys.exit(REFUSED)
        if took:
            print(f"took the watch: {session}")
        else:
            print(f"watch owner: {owner['session']}" if owner.get("session") == session else "the watch is free")


def main():
    if len(sys.argv) < 2 or sys.argv[1] not in ("check", "waiting", "mark", "claim", "release", "heartbeat", "owner"):
        sys.exit(__doc__)
    config = prwatch.load()
    if sys.argv[1] in ("claim", "release", "heartbeat", "owner"):
        claims_main(config, sys.argv[1], sys.argv[2:])
    elif sys.argv[1] == "check":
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
    elif sys.argv[1] == "waiting":
        lines = waiting(config)
        if lines:
            print("\n".join([WAITING] + lines))
    else:
        if len(sys.argv) != 5:
            sys.exit("usage: watch-prs.py mark <repo> <pr> <head>")
        mark(config, prwatch.find_repo(config, sys.argv[2]), sys.argv[3], sys.argv[4])


if __name__ == "__main__":
    main()
