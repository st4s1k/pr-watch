"""A start record that says "started" while its session has no live process (DECISIONS: "A session is live while its
process runs…"): ended with "no process ran", by the sweep (start.sweep) and by Resume (start.start), so Resume does not
refuse with "PR Watch's session is on it already". Not the tmux pane alone: a failed tmux read counts the pane as
running, a Claude stuck exiting keeps its pane up, and a window that went keeps its record until the next check.
A record younger than COMING_UP is only coming up (its process starts, or a second click): never ended here."""
from __future__ import annotations

import sys
from datetime import timedelta
from typing import Any

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import boot, clock  # noqa: E402
from tickets import starts  # noqa: E402

NO_PROCESS = "no process ran"
COMING_UP = timedelta(minutes=2)                       # a start this young is still coming up: not ended


def how(host: Any, acts: Any, config: dict, record: dict) -> str:
    """How the "started" record's session ended, "" while it runs: its window's end (acts.ended()), else NO_PROCESS
    for a record over COMING_UP old whose session has no live process (acts.process(): False; None, unknown, counts as
    running). A window left up with no process is closed."""
    said = acts.ended(config, record)
    if said or host.clock() - clock.parse_stamp(record["at"]) < COMING_UP or acts.process(config, record) is not False:
        return said
    acts.close(config, record, NO_PROCESS)
    return NO_PROCESS


def change(host: Any, acts: Any, config: dict, record: dict) -> dict:
    """The "started" record's end as its fields ({} while it runs): kept "ended" and "crashed", nobody ended it."""
    said = how(host, acts, config, record)
    return {"state": "ended", "error": said, "crashed": True, "bootEnded": boot.between(clock.parse_stamp(record["at"]))} \
        if said else {}


def settle(host: Any, state_dir: str, config: dict, acts: Any, story: str, record: dict) -> dict:
    """The story's `record`, ended in the file when it says "started" with its session gone (change()), and the new
    record; `record` itself while it runs. One line in actions.log."""
    ended = change(host, acts, config, record) if record.get("state") == "started" else {}
    value = dict(record, **ended, at=host.clock().strftime(clock.STAMP))
    if not ended or not starts.settle(state_dir, story, record, value):
        return record
    host.log(state_dir, f"{record.get('key')}: PR Watch's session on it ended: {ended['error']}")
    return value
