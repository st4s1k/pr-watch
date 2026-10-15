"""A queued review starts at once while its queue (PR reviews or My PRs) has a free worker, not at the end of the
watcher's whole check. The maintainer: "my prs new review shows Go first, while a new worker hasn't picked up the job
yet, even though there were free workers", then "what's the point of go first if it automatically picked up and
there's little time it is visible".

- after_look(): the check (pr-watchd.py), right after it read a repo, queues that repo's events and, with one decided
  "auto" and a PR reviews worker free, runs the start step there: background.tick() with that repo's needs (its PRs
  that need no pass leave the queue first, the other repos' stay), under start.lock as Review now's, with the same
  checks just before a pass starts (the switches, the working hours, the limits, the wait for an author, a head
  already reviewed). One that must wait stays queued; the end of the check starts what is left, your own PRs too
  (queued there, right after the cards are written: bin/mineevent.py). While a start fails (failing.json) only the
  end of the check tries it, once per check as before: that repo's PRs there (a folder, clone or fetch), that PR
  (its own start: "web#77"), or every PR (not logged in, tmux).
- due(): between two checks the LaunchAgent's tick (every 10 s) runs the start step alone when a queued PR's quiet
  wait ended since the last check and the last start alone, or a worker came free (freed(): a pass ended, its time
  limit, your Stop) since the last start step began (stepped(), from background.tick()) and the last start alone,
  while PRs are queued or a paused pass waits to go on (bin/pausepass.py); and while a pause waits for its pass's
  own step, so it lands within a tick. Not in Manual: only Check now starts then (the time keeper lands a pause).
The page shows Go first only while every worker of its queue is busy; with a free one the panel's queued row says
"starting" (dashboard/ui/queuestart/). The queue, the start step and the watcher's marks are the top's (top.py)."""
from __future__ import annotations

import json
import os
import re
import sys
from datetime import datetime
from typing import Any, Dict, List, Optional, Sequence, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from core.log import log_action, one_line  # noqa: E402
from reviews.top import Said, Top  # noqa: E402

Event = Tuple[Dict[str, Any], int, List[str], str, Optional[str]]   # (repo, PR, its lines, why, its line in the check)

QUEUE = "prs"                                          # the check's events: other people's PRs (yours: mineevent.py)
FREED, STEPPED = "freed", "start-step"                 # background/: when a worker last came free, when the start
                                                       # step last began
HOLDS = ("Update", "Shut down")                        # a Stop of theirs frees no worker: nothing may start meanwhile


def needs_of(lines: Sequence[str]) -> Set[int]:
    """The PRs a repo's lines in this check name ("PR 215 ..."): the ones that need a pass (background.tick())."""
    return {int(line.split()[1]) for line in lines if re.match(r"PR \d+ ", line)}


def queue_events(top: Top, config: Dict[str, Any], events: Sequence[Event]) -> List[Said]:
    """Each event (repo, pr, lines, why, its line in the check) in the queue (the top's queue()). Returns what to
    log."""
    said: List[Said] = []
    for repo, number, lines, why, line in events:
        said += top.queue(config, repo, number, lines, why, event=line)
    return said


def free(top: Top, config: Dict[str, Any], queue: str) -> bool:
    """True while `queue` ("prs", "mine") has a worker no pass takes (the top's busy_workers() and at_once())."""
    busy = top.busy_workers(config, read_map(os.path.join(config["state_dir"], "background"), "sessions.json"))
    return busy[queue] < top.at_once(config, queue)


def after_look(top: Top, config: Dict[str, Any], repo: Dict[str, Any], lines: Sequence[str],
               waits: Sequence[Event]) -> List[Event]:
    """The check's step 4 for one repo, right after its look and its cards: its events among `waits` (the check's,
    as queue_events() takes them) queued now and, with one decided "auto" and a PR reviews worker free, the start
    step now. Not after Shut down. Returns the events it queued; what fails goes to actions.log, and the end of the
    check queues the others and starts what is left."""
    events: List[Event] = [wait for wait in waits if wait[0]["name"] == repo["name"]]
    queued: List[Event] = []
    try:
        said, queued = queue_events(top, config, events), events
        top.tell(config, said)                            # a wait for the author that starts or ends
        failing = read_map(os.path.join(config["state_dir"], "background"), "failing.json")   # a start that fails
        if any(why == "auto" for *_, why, _ in events) and not top.off_state(config) and free(top, config, QUEUE) \
                and "" not in failing:
            top.tell(config, top.tick(config, {repo["name"]: needs_of(lines)}, skip=set(failing)))
    except Exception as failure:
        log_action(config["state_dir"], f"{repo['name']}: background start after its look failed: "
                                        f"{one_line(failure)}; the end of the check tries again")
    return queued


def due(top: Top, config: Dict[str, Any], now: datetime) -> bool:
    """True when a queued PR's quiet wait ended since the last check and the last start step alone, or a worker came
    free since the last start step began and the last start alone, while PRs are queued or a pass is paused; or a
    pause waits for its pass's step: the tick then starts the next (pr-watchd.py), not the next check, which may be an
    hour away. Not in Manual (only Check now, or picking an interval and its check, starts it then)."""
    state, folder = config["state_dir"], os.path.join(config["state_dir"], "background")
    entries = [entry for entry in read(folder, "queue.json") if isinstance(entry, dict)]
    marks = [clock.parse_stamp(stamp) for stamp in (top.mark_of(state, top.DONE_FILE),
                                                     top.mark_of(state, top.QUIET_FILE)) if stamp]
    since = max(marks) if marks else None
    quiet = [end for end in (top.quiet_until(config, entry) for entry in entries) if end and end <= now]
    freed_at = top.mark_of(folder, FREED)
    filled = max(filter(None, (top.mark_of(folder, STEPPED), top.mark_of(state, top.QUIET_FILE))),
                 default="")                               # the last start step, or start alone (one that failed)
    records = [record for record in read_map(folder, "sessions.json").values() if isinstance(record, dict)
               and not record.get("passEndedAt")]
    return any(since is None or end > since for end in quiet) or any(record.get("pausing") for record in records) \
        or bool((entries or any(record.get("paused") for record in records)) and freed_at   # a paused pass goes on
                and filled <= freed_at <= now.strftime(clock.STAMP))   # the same second: once more; never one in
                                                                         # the future (a clock set back)


def read(folder: str, name: str, kind: type = list) -> Any:
    """A list (kind: or a dict) in <folder>/<name>; an empty one when it is missing, not JSON or not of that kind."""
    try:
        with open(os.path.join(folder, name)) as source:
            data = json.load(source)
    except (OSError, ValueError):
        return kind()
    return data if isinstance(data, kind) else kind()


def read_map(folder: str, name: str) -> Dict[str, Any]:
    return read(folder, name, dict)


def freed(config: Dict[str, Any], by: Optional[str] = None, queue: Optional[str] = None) -> None:
    """A worker came free: a pass ended (background.ended()), its time limit (settle_one()) or a Stop (end(); by: who
    pressed it, none of HOLDS); due() starts the next. Not a session that died: a Claude Code that fails at its start
    would take the queue one PR a tick. queue ("prs", "mine"): its own mark too, "freed.prs" (a paused pass of that
    queue goes on: bin/pausepass.py)."""
    if by not in HOLDS:
        mark(config, FREED)
        if queue:
            mark(config, f"{FREED}.{queue}")


def stepped(config: Dict[str, Any]) -> None:
    """background.tick()'s, as its start step begins: a worker that came free before is this step's to fill."""
    mark(config, STEPPED)


def mark(config: Dict[str, Any], name: str) -> None:
    """background/<name>: now, best-effort (a mark not written only waits for the next check)."""
    try:
        files.write_text(os.path.join(config["state_dir"], "background", name), clock.clock().strftime(clock.STAMP))
    except OSError:
        pass
