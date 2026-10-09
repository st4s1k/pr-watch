"""What Auto-rebase and Rebase now (auto.py, now.py) last did to each PR of yours, in <state_dir>/rebase/<repo>.json:
{"<pr>": {"state": "rebased"|"skipped"|"current", "why", "text", "detail", "main", "head", "newHead", "patches",
"changedFiles", "check", "local", "at", "files": the files in conflict, "pushes"}}. The My PRs card shows it.

"pushes" ([[the head pr-watch pushed over, the head it pushed, the base it was on], …], the last PUSHES) is kept
across the PR's later results: the PRs of yours built on it find there the push that left them behind (stack.py),
also after a later rebase, skip or push of it."""
from __future__ import annotations

import os
import sys
from typing import Any, Collection, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

FOLDER = "rebase"                                      # <state_dir>/rebase/<repo>.json: the last result per PR
PUSHES = 5                                             # pr-watch's pushes of a PR kept for the PRs built on it


def path(config: Dict[str, Any], repo_name: str) -> str:
    return os.path.join(config["state_dir"], FOLDER, f"{repo_name}.json")


def results(config: Dict[str, Any], repo_name: str) -> Dict[int, Dict[str, Any]]:
    """{pr number: its last result}."""
    data = files.read_json(path(config, repo_name))
    return {int(number): result for number, result in data.items() if str(number).isdigit() and isinstance(result, dict)}


def pushes(result: Optional[Dict[str, Any]]) -> List[List[Any]]:
    """pr-watch's pushes of the PR, oldest first: [[old head, new head, base], …]; a result written before they were
    kept counts with its own push."""
    result = result or {}
    kept = [list(push) for push in result.get("pushes") or [] if isinstance(push, list) and len(push) == 3]
    if not kept and result.get("state") == "rebased" and result.get("head") and result.get("newHead"):
        kept = [[result["head"], result["newHead"], result.get("base")]]
    return kept


def save(config: Dict[str, Any], repo_name: str, number: int, result: Dict[str, Any]) -> None:
    """Keeps `result` as the PR's last, with pr-watch's pushes of it so far (and this one, when it pushed)."""
    target = path(config, repo_name)
    os.makedirs(os.path.dirname(target), exist_ok=True)
    data = {str(key): value for key, value in results(config, repo_name).items()}
    kept = pushes(data.get(str(number)))
    if result.get("state") == "rebased" and [result["head"], result["newHead"], result.get("base")] not in kept:
        kept.append([result["head"], result["newHead"], result.get("base")])
    data[str(number)] = dict(result, pushes=kept[-PUSHES:]) if kept else result
    files.write_json(target, data)


def due(config: Dict[str, Any], repo_name: str, number: int, main: str, head: str) -> bool:
    """False when this (main head, PR head) pair was tried already."""
    last = results(config, repo_name).get(int(number)) or {}
    return not (last.get("main") == main and last.get("head") == head)


def forget_closed(config: Dict[str, Any], repo_name: str, open_numbers: Collection[int]) -> None:
    """Drops the results of PRs no longer open."""
    kept = results(config, repo_name)
    if set(kept) - set(open_numbers):
        files.write_json(path(config, repo_name), {str(n): r for n, r in kept.items() if n in open_numbers})
