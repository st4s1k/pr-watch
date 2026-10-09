"""My PRs' red line: an own PR whose branch lacks its base's head (the default branch, or the branch of another PR it
is stacked on), and how many of the base's commits it lacks. Only a hint for the card: nothing goes to GitHub.

The base's head comes from the check's read of the cards (bin/cardread.py) where it can: main's head, or the open PR
whose head branch the base is (its head and number: "1 commit of feature/x (#72)"); a base that is neither is read
with each read, as main's head is (branches/<base>). The compare <base head>...<PR head> is kept per head and base
head, and with the card (compared()), so the next check asks GitHub only after a push or a move of the base (known()).
Every call here is the host's github.once: one try of 10 s at most, never the retries nor the host's out-of-reach mark
of the reads the cards need; a failure is no count for RETRY seconds of the host's clock in the check that met it (each
check is a process of its own), then asked again.
"""
from __future__ import annotations

import sys
import threading
import urllib.parse
from typing import Any, Dict, Hashable, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402

KEPT: Dict[Any, Any] = {}                              # (repo, head, base head) -> {behind: commits of the base the
                                                       # head lacks, base}
FAILED: Dict[Any, float] = {}                          # the same keys, and ("branch", repo, base) -> when it failed
RETRY = 600                                            # seconds: asked again after
LOCK = threading.Lock()
NONE = {"behind": 0, "base": None}


def failed_lately(host: Host, key: Hashable) -> bool:
    with LOCK:
        return host.clock().timestamp() - FAILED.get(key, -RETRY) < RETRY


def keep(store: Dict[Any, Any], key: Hashable, value: Any) -> None:
    with LOCK:
        store[key] = value
        if store is KEPT:
            FAILED.pop(key, None)
        while len(store) > 500:                        # the oldest go first
            store.pop(next(iter(store)))


def failed(host: Host, key: Hashable) -> None:
    keep(FAILED, key, host.clock().timestamp())


def tips(listed: List[Dict[str, Any]], branch: str, main: str) -> Dict[str, Dict[str, Any]]:
    """{base name: {"sha", "pr"}}: the heads a PR's base can be known by from the read itself: the default branch
    (main's head, no PR) and each open PR's head branch in this repo (its head and number; never a fork's)."""
    found = {pr["headRefName"]: {"sha": pr["headRefOid"], "pr": pr["number"]} for pr in listed
             if pr.get("headRefName") and pr.get("headRefOid") and not pr.get("isCrossRepository")}
    found[branch] = {"sha": main, "pr": None}
    return found


def branch_head(host: Host, config: Dict[str, Any], base: str) -> Optional[str]:
    """The head sha of a base no PR of the read names, or None (asked again after RETRY when it failed)."""
    key = ("branch", config["repo"], base)
    if failed_lately(host, key):
        return None
    try:
        return host.github.once(config["host"], "api", f"repos/{config['repo']}/branches/{urllib.parse.quote(base)}",
                                "--jq", "{sha: .commit.sha}")["sha"]
    except Exception:
        failed(host, key)
        return None


def behind_by(host: Host, config: Dict[str, Any], head: str, tip: str) -> Dict[str, Any]:
    """How many commits of a base whose head is `tip` a branch lacks and where it left that base (compare
    tip...head: {"behind", "base": the merge base's sha}), kept per head and tip."""
    key = (config["repo"], head, tip)
    with LOCK:
        if key in KEPT:
            return KEPT[key]
    if failed_lately(host, key):
        return NONE
    try:
        read = host.github.once(config["host"], "api", f"repos/{config['repo']}/compare/{tip}...{head}?per_page=1",
                                "--jq", "{behind: .behind_by, base: .merge_base_commit.sha}")
        behind = {"behind": int(read["behind"] or 0), "base": read.get("base") or None}
    except Exception:
        failed(host, key)
        return NONE
    keep(KEPT, key, behind)
    return behind


def lacks(host: Host, config: Dict[str, Any], base: str, tip: Optional[Dict[str, Any]], head: str) -> Dict[str, Any]:
    """What an own PR's branch lacks of its base: {"behind", "base": where it left the base, "pr": the PR whose branch
    the base is, "tip": the base's head compared with}. tip: the base's head as the read knows it (tips()), else None:
    read here, in this same task."""
    sha = tip["sha"] if tip else branch_head(host, config, base)
    return dict(behind_by(host, config, head, sha) if sha else NONE, pr=tip["pr"] if tip else None, tip=sha)


def known(repo: str, head: Optional[str], compared: Any) -> None:
    """A compare an earlier check kept with the card (compared()): not asked again for that head and base head."""
    if isinstance(compared, dict) and isinstance(compared.get("tip"), str) and isinstance(compared.get("behind"), int):
        keep(KEPT, (repo, head, compared["tip"]), {"behind": compared["behind"], "base": compared.get("base")})


def compared(repo: str, head: str, tip: Optional[str]) -> Optional[Dict[str, Any]]:
    """The compare kept for this head and base head, {"tip", "behind", "base"}, to keep with the card; else None."""
    with LOCK:
        found = KEPT.get((repo, head, tip))
    return dict(found, tip=tip) if found and tip else None


def wanted(pr: Dict[str, Any]) -> bool:
    """True when the card needs the compare: the repo's Stale main check is red, or the repo has none."""
    return not pr.get("staleMain") or pr["staleMain"].get("state") == "red"


def behind_main(pr: Dict[str, Any], branch: str, main: str, behind: int = 0, forked: Optional[str] = None,
                base_pr: Optional[int] = None) -> Optional[Dict[str, Any]]:
    """An own PR whose branch lacks its base's head, for its My PRs line and prompt: {"branch": the base, "main": the
    default branch's short sha (None for another base), "forked": the short sha the branch left its base at (when
    compare was asked), "behind": how many of the base's commits it lacks (0: not known), "pr": the PR whose branch
    the base is, "conflicts"}, or None. A red Stale main links the PR's page on the card (ui/stalemain), not its run.
    Behind: the repo's Stale main check is red, or (without that workflow) the base's head is not in the branch;
    conflicts: GitHub says the PR conflicts with its base."""
    stale = pr.get("staleMain") or {}
    base = pr.get("base") or branch
    conflicts = pr.get("mergeable") == "CONFLICTING"
    if not (conflicts or stale.get("state") == "red" or behind > 0):
        return None
    return {"branch": base, "main": main[:7] if base == branch else None, "forked": forked[:7] if forked else None,
            "behind": behind, "pr": base_pr, "conflicts": conflicts}
