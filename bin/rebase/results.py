"""What Auto-rebase and Rebase now (auto.py, now.py) last did to each PR of yours, in <state_dir>/rebase/<repo>.json:
{"<pr>": {"state": "rebased"|"skipped"|"current", "why", "text", "detail", "main", "head", "newHead", "patches",
"changedFiles", "check", "local", "at", "files": the files in conflict, "pushes"}}. The My PRs card shows it.

"pushes" ([[the head pr-watch pushed over, the head it pushed, the base it was on], …], the last PUSHES) is kept
across the PR's later results: the PRs of yours built on it find there the push that left them behind (stack.py),
also after a later rebase, skip or push of it. A push PR Watch's own fix session made on Auto-push's word counts too
(fix_pushed(): [old head, new head, None, "fix"])."""
from __future__ import annotations

import os
import sys
from typing import Any, Collection, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.host import Host  # noqa: E402

FOLDER = "rebase"                                      # <state_dir>/rebase/<repo>.json: the last result per PR
PUSHES = 5                                             # pr-watch's pushes of a PR kept for the PRs built on it
FIX = "fix"                                            # a push's 4th field: PR Watch's own fix session made it


def path(config: Dict[str, Any], repo_name: str) -> str:
    return os.path.join(config["state_dir"], FOLDER, f"{repo_name}.json")


def results(host: Host, config: Dict[str, Any], repo_name: str) -> Dict[int, Dict[str, Any]]:
    """{pr number: its last result}; a broken file is kept aside and said in Errors (core.files.read_own)."""
    data = files.read_own(path(config, repo_name), host.report, state_dir=config["state_dir"])
    return {int(number): result for number, result in data.items() if str(number).isdigit() and isinstance(result, dict)}


def pushes(result: Optional[Dict[str, Any]]) -> List[List[Any]]:
    """pr-watch's pushes of the PR, oldest first: [[old head, new head, base], …], a fix session's with FIX after
    them; a result written before they were kept counts with its own push."""
    result = result or {}
    kept = [list(push) for push in result.get("pushes") or [] if isinstance(push, list) and len(push) in (3, 4)]
    if not kept and result.get("state") == "rebased" and result.get("head") and result.get("newHead"):
        kept = [[result["head"], result["newHead"], result.get("base")]]
    return kept


def save(host: Host, config: Dict[str, Any], repo_name: str, number: int, result: Dict[str, Any]) -> None:
    """Keeps `result` as the PR's last, with pr-watch's pushes of it so far (and this one, when it pushed)."""
    target = path(config, repo_name)
    os.makedirs(os.path.dirname(target), exist_ok=True)
    data = {str(key): value for key, value in results(host, config, repo_name).items()}
    kept = pushes(data.get(str(number)))
    if result.get("state") == "rebased" and [result["head"], result["newHead"], result.get("base")] not in kept:
        kept.append([result["head"], result["newHead"], result.get("base")])
    data[str(number)] = dict(result, pushes=kept[-PUSHES:]) if kept else result
    files.write_json(target, data)


def fix_pushed(host: Host, config: Dict[str, Any], repo_name: str, number: int, old: str, new: str) -> None:
    """Keeps a push PR Watch's own fix session made on Auto-push's word (bin/pushseen.py) with the PR's pushes, its
    last result unchanged: the PRs built on it follow it at the next check (stack.py)."""
    target = path(config, repo_name)
    os.makedirs(os.path.dirname(target), exist_ok=True)
    data = {str(key): value for key, value in results(host, config, repo_name).items()}
    last = data.get(str(number)) or {}
    kept = [push for push in pushes(last) if push[1] != new] + [[old, new, None, FIX]]
    data[str(number)] = dict(last, pushes=kept[-PUSHES:])
    files.write_json(target, data)


def due(host: Host, config: Dict[str, Any], repo_name: str, number: int, main: str, head: str) -> bool:
    """False when this (main head, PR head) pair was tried already."""
    last = results(host, config, repo_name).get(int(number)) or {}
    return not (last.get("main") == main and last.get("head") == head)


def forget_closed(host: Host, config: Dict[str, Any], repo_name: str, open_numbers: Collection[int]) -> None:
    """Drops the results of PRs no longer open."""
    kept = results(host, config, repo_name)
    if set(kept) - set(open_numbers):
        files.write_json(path(config, repo_name), {str(n): r for n, r in kept.items() if n in open_numbers})
