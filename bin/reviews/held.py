"""Why a review pass waits and until when, kept once: <state_dir>/background/held.json,
{"web#77": {"usage": {"since", "until", "limit": "week budget"}}, "*": {"limit": {"since", "until"}}}. The key is a
PR ("web#77") or EVERY ("*": every pass, as Claude's plan limit holds them); the reason is `limit` (Claude's plan),
`usage` (a limit of Settings' Usage tab), later `network`, `hours` and `pause`; the stamps are UTC (clock.STAMP).
Every hold is written by hold() and ended by end(); every reader (the start step, the card, the panel) asks
in_force(): of the holds on a PR and on every pass, the one that ends last, so the pass waits for the last and the card
names that one. Two older files are folded in once: usageheld.json and planlimit.json.

Why: why a pass waits was kept in five files, each with its own reason and end; two holds that ended at different
times let a pass start while another still held it, or named the wrong reason on its card (dev/specs/state-machine.md:
"Paused, from any state, back where it was after")."""
from __future__ import annotations

import contextlib
import os
import sys
from datetime import datetime, timezone
from typing import Any, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.files import locked, write_json  # noqa: E402
from reviews import records  # noqa: E402

FILE = "held.json"
EVERY = "*"                                            # the key of a hold on every pass
OLDER = {"usageheld.json": "usage", "planlimit.json": "limit"}   # the files folded in: the reason each one held for


def stamp(moment: datetime) -> str:
    return moment.astimezone(timezone.utc).strftime(clock.STAMP)


def hold(config: Dict[str, Any], key: str, reason: str, until: str, now: datetime, longest: bool = False,
         **more: Any) -> Optional[Dict[str, Any]]:
    """The hold of `reason` on `key` set to end at `until` (more: the reason's own words, "limit" of a usage hold).
    Its `since` stays while it is set again. With `longest`, a hold in force that ends later than `until` stays as it
    is. Returns the hold of that reason that was in force before, else None."""
    fold(config)
    path = records.home(config, FILE)
    with locked(path):
        everything = records.load(path, {})
        before = in_force_of(everything.get(key, {}).get(reason), now)
        found = {"since": before["since"] if before else stamp(now), "until": until, **more}
        kept = longest and before and before["until"] >= until   # a hold that ends later stays as it is
        if not kept and everything.get(key, {}).get(reason) != found:
            write_json(path, {**everything, key: {**everything.get(key, {}), reason: found}})
    return before


def end(config: Dict[str, Any], key: str, reason: str, now: Optional[datetime] = None) -> Optional[Dict[str, Any]]:
    """The hold of `reason` on `key` taken off; returns it, or None when there was none. With `now`, only a hold whose
    time is over goes."""
    fold(config)
    path = records.home(config, FILE)
    with locked(path):
        everything = records.load(path, {})
        found = everything.get(key, {}).get(reason)
        if not found or (now is not None and found["until"] > stamp(now)):
            return None
        left = {name: one for name, one in everything[key].items() if name != reason}
        others = {name: holds for name, holds in everything.items() if name != key}
        write_json(path, {**others, **({key: left} if left else {})})
    return found


def get(config: Dict[str, Any], key: str, reason: str) -> Optional[Dict[str, Any]]:
    """The hold of `reason` on `key` as kept, its time over or not; None when there is none."""
    return load(config).get(key, {}).get(reason)


def in_force(config: Dict[str, Any], key: str, now: datetime) -> Optional[Dict[str, Any]]:
    """{"reason", "since", "until", ...} of the hold that holds the PR `key` now and ends last (its own holds and
    those on every pass), or None."""
    everything, forced = load(config), []
    for name in (key, EVERY):
        for reason, found in everything.get(name, {}).items():
            if found := in_force_of(found, now):
                forced.append(dict(found, reason=reason))
    return max(forced, key=lambda found: found["until"], default=None)


def in_force_of(found: Optional[Dict[str, Any]], now: datetime) -> Optional[Dict[str, Any]]:
    return found if found and found["until"] > stamp(now) else None


def load(config: Dict[str, Any]) -> Dict[str, Dict[str, Dict[str, Any]]]:
    """held.json's content, the older files folded into it first."""
    fold(config)
    return records.load(records.home(config, FILE), {})


def fold(config: Dict[str, Any]) -> None:
    """The older files' holds moved into held.json, once; the files go. A hold from before has no `since`: now."""
    older = {name: records.home(config, name) for name in OLDER if os.path.exists(records.home(config, name))}
    if not older:
        return
    path = records.home(config, FILE)
    with locked(path):
        everything = records.load(path, {})
        for name, source in older.items():
            found = records.load(source, {})
            for key, one in (found.items() if name == "usageheld.json" else [(EVERY, found)] if found else []):
                everything.setdefault(key, {}).setdefault(OLDER[name], dict(one, since=clock.now()))
            with contextlib.suppress(FileNotFoundError):   # another reader folded it meanwhile
                os.remove(source)
        write_json(path, everything)
