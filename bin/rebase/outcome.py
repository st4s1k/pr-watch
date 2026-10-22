"""What became of one PR of yours at a rebase's turn: whether it may be tried now (ready(): one try per (main head, PR
head) pair, a skip is tried again only when either moves), whether main is in it already (on_main(), kept as
"current"), its result kept for the card with its actions.log line and, for a skip, one warning in errors.log
(record()), and what its My PRs card shows of it (card()). The results: results.py. Each push or skip, and a base
set alone (basemerged.py), fires the host's rebase.done point (done()): the top tells the PR's ticket's session."""
from __future__ import annotations

import sys
from typing import Any, Collection, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from core.clock import STAMP  # noqa: E402
from core.github import pr_url  # noqa: E402
from core.host import Host  # noqa: E402
from rebase import results, stackstates, words  # noqa: E402

SOURCE = "auto-rebase"                                 # its records in errors.log
DONE = "rebase.done"                                   # the host's point fired after each push, skip or base set
AFTER = {"rebased": "rebased", "current": "retargeted", "skipped": "skipped"}   # a result's state, its stack state
AGAIN = {"moved": "the PR it is built on is rebased again",   # a stacked skip is tried again once its base PR moves
         "fixed": "the PR it is built on is pushed again"}


def card(result: Any, head: Optional[str]) -> Optional[Dict[str, Any]]:
    """What Auto-rebase did to this PR at its head, for its card: a push that made this head, or a skip of this head;
    None for anything older or a PR already on main."""
    if not isinstance(result, dict) or not head:
        return None
    if result.get("state") == "rebased" and result.get("newHead") == head:
        return {key: result.get(key) for key in ("state", "text", "at", "main", "base", "head", "newHead", "detail")}
    if result.get("state") == "skipped" and result.get("head") == head:
        return {key: result.get(key) for key in ("state", "why", "text", "at", "main", "base", "detail", "files")}
    return None


def ready(host: Host, config: Dict[str, Any], repo: Dict[str, Any], where: str, number: int, main: str, head: str,
          busy: Collection[int]) -> bool:
    """True when the PR may be tried now: not tried at this (main head, PR head), no private review of it runs, and
    its head is fetched (else the next check)."""
    return results.due(host, config, repo["name"], number, main, head) and number not in busy \
        and not git.run(where, "cat-file", "-e", f"{head}^{{commit}}")[0]


def on_main(host: Host, config: Dict[str, Any], repo: Dict[str, Any], where: str, number: int, main: str,
            head: str) -> bool:
    """True when the PR's head has main in it already (kept as "current", unless its own push made that head)."""
    if git.run(where, "merge-base", "--is-ancestor", main, head)[0]:
        return False
    note_current(host, config, repo["name"], number, main, head)
    return True


def note_current(host: Host, config: Dict[str, Any], repo_name: str, number: int, main: str, head: str) -> None:
    """Keeps "current": nothing to do for this PR head on `main`; never over what its card shows for that head."""
    if card(results.results(host, config, repo_name).get(int(number)), head) is None:
        results.save(host, config, repo_name, number, {"state": "current", "main": main, "head": head,
                                                 "at": host.clock().strftime(STAMP)})


def record(host: Host, config: Dict[str, Any], repo: Dict[str, Any], number: int, head: str,
           result: Dict[str, Any]) -> str:
    """Keeps a result for the card, its actions.log line and, for a skip, its warning in Errors; returns the line."""
    results.save(host, config, repo["name"], number, result)
    tag = f"{repo['name']} PR {number}"
    if result["state"] == "rebased":
        line = f"{tag}: {result['text']}, pushed {head[:7]} -> {result['newHead'][:7]}"
    else:
        line = f"{tag}: {result['text']}"
        kind = (result.get("parent") or {}).get("kind") or ""
        stacked = kind in words.STACKED                # on another PR: the conflict pass reads main
        moves = AGAIN.get(kind, "main moves")
        host.report(SOURCE, "warning", f"{repo['name']} #{number}: {result['text']}", detail=result.get("detail"),
                    fix_hint=("Nothing was pushed. Its My PRs card shows a suggested resolution once the "
                              "conflict pass has run (Settings → Reviews: Suggest how to resolve conflicts with "
                              "main). " if result.get("why") == "conflicts" and not stacked
                              else "Nothing was pushed. ")
                             + "Copy as prompt on its My PRs card gives the branch's state as text; it is tried "
                             f"again by itself once {moves} or the branch moves.",
                    link=pr_url(repo, number), state_dir=config["state_dir"], repo=repo["name"])
    host.log(config["state_dir"], line)
    done(host, config, repo, number, result)
    return line


def moved(config: Dict[str, Any], repo: Dict[str, Any], number: int, result: Dict[str, Any]) -> None:
    """A PR built on another (its result names the PR below: merged, or moved by a rebase or a fix session) logs
    its move in the stack table, with the PR below and the owner of the next step in the line."""
    parent = result.get("parent") or {}
    state = AFTER.get(result.get("state") or "")
    if state and (parent.get("kind") == "merged" or parent.get("kind") in words.STACKED):
        below = f"{repo['name']}#{parent['number']} {'merged' if parent['kind'] == 'merged' else 'moved'}"
        owner = "you" if state == "skipped" else stackstates.APP
        stackstates.log(config["state_dir"], repo["name"], number, state, stackstates.APP,
                        f"{below} · {result.get('text') or 'its base is main already'} · owner {owner}")


def done(host: Host, config: Dict[str, Any], repo: Dict[str, Any], number: int, result: Dict[str, Any]) -> None:
    """The host's rebase.done point, after the result is kept and logged in the stack table: the top tells the PR's
    ticket's session."""
    moved(config, repo, int(number), result)
    host.fire(DONE, config, repo, int(number), result)
