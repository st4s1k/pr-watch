"""A switch turned off takes the PRs it stops off the review queue at once (<state_dir>/background/queue.json,
bin/background.py), told by Save's save.done point (saved(): bin/settings/save.py). Which PRs each switch stops
is its caller's to say (bin/autotakes.py rows(): automatic review, a repo's Auto review, My PRs' Auto review). A
running pass is left alone. One actions.log line per PR. since(): since when settings.log says a switch is off, for
the line of a PR that does not start (bin/background.py, bin/autotakes.py)."""
from __future__ import annotations

import json
import os
import sys
from datetime import datetime, timezone
from typing import Any, Callable, Collection, Iterable, List, Mapping, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from core.log import SETTINGS_LOG, log_action  # noqa: E402

Stops = Callable[[Mapping[str, Any]], bool]            # which queue entries a switch stops
Row = Tuple[str, Stops, str]                           # (the config key that went off, which entries, why they leave)
RowsOf = Callable[[Mapping[str, Any]], Iterable[Row]]  # a config's rows, one per switch (bin/autotakes.py rows())


def saved(config: Mapping[str, Any], changed: List[Tuple[str, Any, Any]], rows: Iterable[Row]) -> None:
    """A save's changes, (key, old value, new value) each: a switch that went off now (on before, or left out: on
    by default) drops what it stops (drop())."""
    drop(config, {key for key, before, after in changed if before is not False and after is False}, rows)


def drop(config: Mapping[str, Any], off: Collection[str], rows: Iterable[Row]) -> None:
    """The keys in `off` went from on to off in this save: what each stops leaves the queue. rows: (the config key,
    which entries it stops, why they leave), one per switch."""
    for key, which, why in rows:
        if key in off:
            drop_from_line(config, which, why)


def drop_from_line(config: Mapping[str, Any], which: Stops, why: str) -> None:
    """The queue entries `which` says (a function of the entry) taken off the line, each with one actions.log line."""
    path = os.path.join(config["state_dir"], "background", "queue.json")
    if not os.path.exists(path):
        return
    with files.locked(path):                           # one writer at a time, as background.queue()
        try:
            with open(path) as source:
                entries = json.load(source)
        except (OSError, ValueError):
            return
        if not isinstance(entries, list):
            return
        gone = [entry for entry in entries if isinstance(entry, dict) and which(entry)]
        if gone:
            files.write_json(path, [entry for entry in entries if entry not in gone])
    for entry in gone:
        log_action(config["state_dir"], f"{entry.get('repo')} PR {entry.get('pr')}: background review dropped "
                                        f"from the queue: {why}")


RENAMED = {"auto_review.on": "auto_review.enabled"}   # a key's name in the lines written before an update moved it


def since(config: Mapping[str, Any], key: str) -> str:
    """" since 17:43": when settings.log last says `key` (or its name before RENAMED) went off; "" when it does not
    say. The update's own "config moved" line says nothing about a switch going off."""
    try:
        with open(os.path.join(config["state_dir"], SETTINGS_LOG)) as log:
            lines = log.read().splitlines()
    except OSError:
        return ""
    keys = [key] + ([RENAMED[key]] if key in RENAMED else [])
    line = next((line for line in reversed(lines) if "config moved:" not in line and any(name in line for name in keys)), "")
    if not any(f"{name}: true → false" in line for name in keys):
        return ""
    try:
        return f" since {clock.when(line.split(' ', 1)[0], datetime.now(timezone.utc))}"   # the log's own clock
    except ValueError:
        return ""
