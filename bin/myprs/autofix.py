"""Auto-fix, per PR: a switch on each My PRs card with open findings (or with its own on), shown while Enable Auto-fix
(auto_fix.on, Fix in My PRs' flow) is on; on by default. On, pr-watch sends that PR's open findings (none
marked Done, Not relevant, Left as is or fixed locally) to the Claude session on its branch now
(dashboard/minethread.py), then each new wave of that PR by itself (bin/threadcarry.py, bin/devtell.py, the hook:
bin/threadhint.py), to fix them, run the repo's tests and stage the change; no commit or push of its own: once all is
settled, the PR's Auto-push tells it to push them in the PR's one commit (bin/pushfixes.py). Off, nothing goes to
your sessions by itself for that PR; Send to my session still tells them, to read. Kept per PR in
<state_dir>/autofix.json ({"<repo>#<PR>": true or false}: false, turned off, stays off); each flip a settings.log
line. New PRs start with Fix on (auto_fix.new_prs, Settings › Automation; on by default): a PR of yours first seen at a
check gets its Auto-fix on (meet()); off, it stays off until you turn it on. The PRs open when meet() first runs are
not new: they keep what they had.

The maintainer: "autofix should be per PR ... so that I would have some time to review the findings, maybe make some
decisions on some of them, dismiss some of them", then "I think the button on the card should say Auto-fix or
something like that, cause Fix may imply only this round of issues", "can be a toggle"; then (2026-10-13) "my tickets
flow enabled starts everything, with auto fix on that pr enabled, as opposed to disabled by default".
"""
from __future__ import annotations

import json
import os
import sys
from typing import Any, Collection, Dict, Iterable, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.log import SETTINGS_LOG, log_action  # noqa: E402
from thread import api as thread  # noqa: E402

FILE = "autofix.json"                                  # in the state folder
SAID = "config changed: auto_fix of {repo} #{pr}: {old} → {new} ({by})"   # settings.log: the Activity panel's
MET = "met"                                            # the file's key once meet() has run: the PRs open then are not new
NEW = "new PR: New PRs start with Fix on"              # who turned a new PR's Auto-fix on, in settings.log


def enabled(config: Dict[str, Any]) -> bool:
    """Enable Auto-fix (auto_fix.on): on unless turned off. Off, pr-watch tells your sessions nothing by itself."""
    return (config.get("auto_fix") or {}).get("on") is not False


def starts_on(config: Dict[str, Any]) -> bool:
    """New PRs start with Fix on (auto_fix.new_prs): on unless turned off."""
    return (config.get("auto_fix") or {}).get("new_prs") is not False


def path(config: Dict[str, Any]) -> str:
    return os.path.join(config["state_dir"], FILE)


def stored(config: Dict[str, Any]) -> Dict[str, bool]:
    """The file as it is: {"<repo>#<PR>": True or False, MET: True once meet() has run}; {} when it does not read."""
    try:
        with open(path(config)) as source:
            data = json.load(source)
        return {key: value for key, value in data.items() if isinstance(value, bool)} if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def read(config: Dict[str, Any]) -> Dict[str, bool]:
    """{"<repo>#<PR>": True} of the PRs whose Auto-fix is on."""
    return {key: True for key, value in known(config).items() if value is True}


def known(config: Dict[str, Any]) -> Dict[str, bool]:
    """{"<repo>#<PR>": its Auto-fix} of each PR seen, on or off."""
    return {key: value for key, value in stored(config).items() if key != MET}


def active(config: Dict[str, Any], repo_name: str, number: Any, kept: Optional[Dict[str, bool]] = None) -> bool:
    """True when pr-watch tells the session on this PR's branch each new finding by itself: Enable Auto-fix on, and
    the PR's own Auto-fix on (kept: read(), when several PRs are asked at once)."""
    return enabled(config) and \
        (read(config) if kept is None else kept).get(thread.key_of(repo_name, number)) is True


def card(config: Dict[str, Any], repo_name: str, number: Any) -> Optional[Dict[str, bool]]:
    """The card's switch: {"on": the PR's Auto-fix}, or None while Enable Auto-fix is off (no switch)."""
    return {"on": active(config, repo_name, number)} if enabled(config) else None


def put(config: Dict[str, Any], repo_name: str, number: Any, on: bool, by: str) -> bool:
    """The PR's Auto-fix set, under its file's lock, and said in settings.log when it changed; True when it did."""
    key = thread.key_of(repo_name, number)
    with files.locked(path(config)):
        now = stored(config)
        if now.get(key, False) is on:
            return False
        files.write_json(path(config), {**now, key: on})   # off is kept: a PR you turned off stays off
    said(config, repo_name, number, on, by)
    return True


def said(config: Dict[str, Any], repo_name: str, number: Any, on: bool, by: str) -> None:
    log_action(config["state_dir"], SAID.format(repo=repo_name, pr=int(number), old=str(not on).lower(),
                                                new=str(on).lower(), by=by), SETTINGS_LOG)


def meet(config: Dict[str, Any], prs: Iterable[Any]) -> None:
    """Your open PRs read well at a check (prs: (repo, number) pairs): each one not seen before is kept, its Auto-fix
    on while New PRs start with Fix on, else off (a settings.log line for each turned on). The first time, the PRs
    open then are not new: each keeps what it had."""
    with files.locked(path(config)):
        now = stored(config)
        first = MET not in now
        new = {thread.key_of(repo_name, number): (repo_name, number) for repo_name, number in prs}
        new = {key: pr for key, pr in new.items() if key not in now}
        if not first and not new:
            return
        on = starts_on(config) and not first
        files.write_json(path(config), {**now, MET: True, **{key: on for key in new}})
    for repo_name, number in (new.values() if on else ()):
        said(config, repo_name, number, True, NEW)


def drop(config: Dict[str, Any], keys: Collection[str]) -> None:
    """The switches of PRs merged or closed ("<repo>#<PR>") go: nothing is left to fix."""
    with files.locked(path(config)):
        now = stored(config)
        if set(keys) & set(now):
            files.write_json(path(config), {key: value for key, value in now.items() if key not in keys})
