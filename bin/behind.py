"""My PRs' red line: an own PR whose branch lacks its base's head (the default branch, or the branch of another PR it
is stacked on), and how many of the base's commits it lacks. Only a hint for the card: nothing goes to GitHub.

The base's head comes from the check's read of the cards (bin/cardread.py) where it can: main's head, or the open PR
whose head branch the base is (its head and number: "1 commit of feature/x (#72)"); a base that is neither is read
with each read, as main's head is (branches/<base>). The compare <base head>...<PR head> is kept per head and base
head, and with the card (compared()), so the next check asks GitHub only after a push or a move of the base (known()). Every call here is one try of 10 s at most, never the retries nor the host's
out-of-reach mark of the reads the cards need; a failure is no count for RETRY seconds in the check that met it (each
check is a process of its own), then asked again.
"""
import json
import os
import subprocess
import sys
import threading
import time
import urllib.parse

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402

KEPT = {}                                              # (repo, head, base head) -> {behind: commits of the base the head lacks, base}
FAILED, RETRY = {}, 600                                # the same keys, and ("branch", repo, base) -> when it failed; asked again after
LOCK = threading.Lock()
NONE = {"behind": 0, "base": None}


def gh_once(host, *args, timeout=10):
    """One gh call, parsed JSON, no retry: for a hint the page can do without. Raises on any failure."""
    done = subprocess.run(["gh", *args], capture_output=True, text=True, env=prwatch.gh_env(host), timeout=timeout)
    if done.returncode:
        raise RuntimeError(prwatch.one_line(done.stderr))
    return json.loads(done.stdout)


def failed_lately(key):
    with LOCK:
        return time.time() - FAILED.get(key, -RETRY) < RETRY


def keep(store, key, value):
    with LOCK:
        store[key] = value
        if store is KEPT:
            FAILED.pop(key, None)
        while len(store) > 500:                        # the oldest go first
            store.pop(next(iter(store)))


def failed(key):
    keep(FAILED, key, time.time())


def tips(listed, branch, main):
    """{base name: {"sha", "pr"}}: the heads a PR's base can be known by from the read itself: the default branch
    (main's head, no PR) and each open PR's head branch in this repo (its head and number; never a fork's)."""
    found = {pr["headRefName"]: {"sha": pr["headRefOid"], "pr": pr["number"]} for pr in listed
             if pr.get("headRefName") and pr.get("headRefOid") and not pr.get("isCrossRepository")}
    found[branch] = {"sha": main, "pr": None}
    return found


def branch_head(config, base):
    """The head sha of a base no PR of the read names, or None (asked again after RETRY when it failed)."""
    key = ("branch", config["repo"], base)
    if failed_lately(key):
        return None
    try:
        return gh_once(config["host"], "api", f"repos/{config['repo']}/branches/{urllib.parse.quote(base)}",
                       "--jq", "{sha: .commit.sha}")["sha"]
    except Exception:
        failed(key)
        return None


def behind_by(config, head, tip):
    """How many commits of a base whose head is `tip` a branch lacks and where it left that base (compare
    tip...head: {"behind", "base": the merge base's sha}), kept per head and tip."""
    key = (config["repo"], head, tip)
    with LOCK:
        if key in KEPT:
            return KEPT[key]
    if failed_lately(key):
        return NONE
    try:
        read = gh_once(config["host"], "api", f"repos/{config['repo']}/compare/{tip}...{head}?per_page=1",
                       "--jq", "{behind: .behind_by, base: .merge_base_commit.sha}")
        behind = {"behind": int(read["behind"] or 0), "base": read.get("base") or None}
    except Exception:
        failed(key)
        return NONE
    keep(KEPT, key, behind)
    return behind


def lacks(config, base, tip, head):
    """What an own PR's branch lacks of its base: {"behind", "base": where it left the base, "pr": the PR whose branch
    the base is, "tip": the base's head compared with}. tip: the base's head as the read knows it (tips()), else None:
    read here, in this same task."""
    sha = tip["sha"] if tip else branch_head(config, base)
    return dict(behind_by(config, head, sha) if sha else NONE, pr=tip["pr"] if tip else None, tip=sha)


def known(repo, head, compared):
    """A compare an earlier check kept with the card (compared()): not asked again for that head and base head."""
    if isinstance(compared, dict) and isinstance(compared.get("tip"), str) and isinstance(compared.get("behind"), int):
        keep(KEPT, (repo, head, compared["tip"]), {"behind": compared["behind"], "base": compared.get("base")})


def compared(repo, head, tip):
    """The compare kept for this head and base head, {"tip", "behind", "base"}, to keep with the card; else None."""
    with LOCK:
        found = KEPT.get((repo, head, tip))
    return dict(found, tip=tip) if found and tip else None


def wanted(pr):
    """True when the card needs the compare: the repo's Stale main check is red, or the repo has none."""
    return not pr.get("staleMain") or pr["staleMain"].get("state") == "red"


def behind_main(pr, branch, main, behind=0, forked=None, base_pr=None):
    """An own PR whose branch lacks its base's head, for its My PRs line and prompt: {"branch": the base, "main": the
    default branch's short sha (None for another base), "forked": the short sha the branch left its base at (when
    compare was asked), "behind": how many of the base's commits it lacks (0: not known), "pr": the PR whose branch
    the base is, "conflicts", "url": the Stale main run}, or None.
    Behind: the repo's Stale main check is red, or (without that workflow) the base's head is not in the branch;
    conflicts: GitHub says the PR conflicts with its base."""
    stale = pr.get("staleMain") or {}
    base = pr.get("base") or branch
    conflicts = pr.get("mergeable") == "CONFLICTING"
    if not (conflicts or stale.get("state") == "red" or behind > 0):
        return None
    return {"branch": base, "main": main[:7] if base == branch else None, "forked": forked[:7] if forked else None,
            "behind": behind, "pr": base_pr, "conflicts": conflicts,
            "url": stale.get("url") if stale.get("state") == "red" else None}
