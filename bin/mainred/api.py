"""The main-red feature: one notification when a repo's main goes red ("trading: main went red", the failing check and
when; a click opens its page), and one when it is green again ("trading: main is green again", how long it was
red), by the host's rule (the Notifications switch, the working hours). From main's own CI, which the cards' read
reads through main_ci (mainci.py) and keeps, compared at each check with what the last one settled (turns.py), kept in
<state_dir>/main-ci.json. README.md beside it: what it takes, what it gives, the files it owns.

It hooks one point, check. Each name it gives is typed where it is defined; tests/typecheck.py checks the types."""
from __future__ import annotations

import os
import sys
from typing import TYPE_CHECKING

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, log  # noqa: E402
from mainred import mainci, turns  # noqa: E402

if TYPE_CHECKING:
    from typing import Any, Dict, Mapping

    from core.host import Host

FILE = "main-ci.json"                                  # {"<repo name>": turns.kept()}
CARDS = "dashboard-cards.json"                         # the cards the check wrote, whole (bin/cardread.py FILE)
SOURCE = "main's CI"                                   # the Errors panel's name for this feature's failures
FAILED = "Main's red and green notifications were not checked"

# main's own CI now, for the cards' read (bin/cardread.py): main_ci(repo, branch, before, now, gh), never raises
main_ci = mainci.read


def _group(name: str) -> str:
    """The notification's group: a repo's green again takes the place of its red."""
    return f"pr-watch-main-{name}"


def _main_url(cards: Mapping[str, Any]) -> str:
    """The repo's main on GitHub, its commits: what a click on "green again" opens."""
    return f"https://{cards.get('host')}/{cards.get('repo')}/commits/{cards.get('branch')}"


def _read_well(cards: Mapping[str, Any]) -> bool:
    return bool(cards) and not cards.get("stale") and not cards.get("error")


def _after_check(host: Host, config: Dict[str, Any], state_dir: str, at: str) -> None:
    """The check's turn. A repo not read well this check keeps what was settled. What is settled is written before
    the notifications: a turn is never told twice, after a restart neither. Never raises: a failure is one record in
    the Errors panel, and the next check tries again."""
    try:
        cards = files.read_tables(os.path.join(state_dir, CARDS)).get("repos") or {}
        path = os.path.join(state_dir, FILE)
        before, kept, notes = files.read_tables(path), {}, []
        for repo in config.get("repos") or []:
            name, found = repo["name"], cards.get(repo["name"]) or {}
            if not _read_well(found):
                if name in before:
                    kept[name] = before[name]
                continue
            note, kept[name] = turns.turn(name, found.get("mainCi"), before.get(name), at, _main_url(found))
            if note:
                notes.append((name, note))
        files.write_json(path, kept)
        for name, note in notes:
            host.notify(config, note["text"], url=note["url"], group=_group(name), subtitle=note["subtitle"],
                        state_dir=state_dir)
        host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)
    except Exception as failure:                          # a full disk: tried again at the next check
        host.report(SOURCE, "error", f"{FAILED}: {log.one_line(failure, 200)}", state_dir=state_dir, recovers=True)


def register(host: Host) -> None:
    """Tells main's turns after each check of the watcher (check)."""
    host.on("check", lambda config, state_dir, at: _after_check(host, config, state_dir, at))
