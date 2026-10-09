"""Auto-fix, per PR: a switch on each My PRs card with open findings (or with its own on), shown while Enable Auto-fix
(auto_fix.on, Fix in My PRs' flow) is on; off by default. On, pr-watch sends that PR's open findings (none
marked Done, Not relevant, Left as is or fixed locally) to the Claude session on its branch now
(dashboard/minethread.py), then each new wave of that PR by itself (bin/threadcarry.py, bin/devtell.py, the hook:
bin/threadhint.py), to fix them, run the repo's tests and stage the change; no commit or push of its own: once all is
settled, the PR's Auto-push tells it to push them in the PR's one commit (bin/pushfixes.py). Off, nothing goes to
your sessions by itself for that PR; Send to my session still tells them, to read. Kept per PR in
<state_dir>/autofix.json ({"<repo>#<PR>": true}); each flip a settings.log line.

The maintainer: "autofix should be per PR ... so that I would have some time to review the findings, maybe make some
decisions on some of them, dismiss some of them", then "I think the button on the card should say Auto-fix or
something like that, cause Fix may imply only this round of issues", "can be a toggle".
"""
from __future__ import annotations

import json
import os
import sys
from typing import Any, Collection, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.log import SETTINGS_LOG, log_action  # noqa: E402
from thread import api as thread  # noqa: E402

FILE = "autofix.json"                                  # in the state folder
SAID = "config changed: auto_fix of {repo} #{pr}: {old} → {new} ({by})"   # settings.log: the Activity panel's


def enabled(config: Dict[str, Any]) -> bool:
    """Enable Auto-fix (auto_fix.on): off unless turned on. Off, pr-watch tells your sessions nothing by itself."""
    return (config.get("auto_fix") or {}).get("on") is True


def path(config: Dict[str, Any]) -> str:
    return os.path.join(config["state_dir"], FILE)


def read(config: Dict[str, Any]) -> Dict[str, bool]:
    """{"<repo>#<PR>": True} of the PRs whose Auto-fix is on."""
    try:
        with open(path(config)) as source:
            data = json.load(source)
        return {key: True for key, value in data.items() if value is True} if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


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
        kept = read(config)
        if kept.get(key, False) is on:
            return False
        kept.pop(key, None)
        files.write_json(path(config), {**kept, **({key: True} if on else {})})
    log_action(config["state_dir"], SAID.format(repo=repo_name, pr=int(number), old=str(not on).lower(),
                                                new=str(on).lower(), by=by), SETTINGS_LOG)
    return True


def drop(config: Dict[str, Any], keys: Collection[str]) -> None:
    """The switches of PRs merged or closed ("<repo>#<PR>") go: nothing is left to fix."""
    with files.locked(path(config)):
        kept = read(config)
        if set(keys) & set(kept):
            files.write_json(path(config), {key: True for key in kept if key not in keys})
