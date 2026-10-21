"""The check's four steps in their one state file, <state_dir>/check-steps.json, written whole as the check goes (the
page reads it in its poll; no timer): the order the check runs them in, each with its state, seconds, summary and lines,
and the check before as "last". The watcher and the Jira read (a process of its own) both write it, under a lock."""
import contextlib
import os
import sys
from datetime import datetime
from typing import Any, Callable, Dict, Iterable, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402

FILE = "check-steps.json"
ORDER = (("github", "Read GitHub"), ("cards", "Write the cards"), ("act", "Act on each PR"), ("jira", "Read Jira"))
JIRA_WAIT = 120                                        # s after the check's end: a Jira read not due never ends its row
Round = Dict[str, Any]


def path(state_dir: str) -> str:
    return os.path.join(state_dir, FILE)


def seconds(then: Optional[str], at: str) -> int:
    """Whole seconds from one stamp to another, 0 when either does not read."""
    try:
        return max(0, int((clock.parse_stamp(at) - clock.parse_stamp(then or "")).total_seconds()))
    except ValueError:
        return 0


def new_round(at: str) -> Round:
    return {"startedAt": at, "endedAt": None, "prs": [],
            "steps": [{"key": key, "name": name, "state": "waiting", "startedAt": None, "seconds": 0, "summary": "",
                       "lines": []} for key, name in ORDER]}


def update(state_dir: str, change: Callable[[Round], None]) -> None:
    """The file read, changed by `change(data)` and written whole, under a lock (after 2 s it goes on without it: a lost
    update is only a word on the panel). A full disk: the check goes on."""
    with contextlib.suppress(OSError):
        with files.held(path(state_dir) + ".lock", wait=2):
            data = files.read_json(path(state_dir))
            change(data)
            files.write_json(path(state_dir), data)


def one(data: Round, key: str) -> Round:
    return next(step for step in data["steps"] if step["key"] == key)


def running(data: Round) -> Optional[Round]:
    return next((step for step in data.get("steps", []) if step["state"] == "running" and step["key"] != "jira"), None)


def begin(state_dir: str, at: str) -> None:
    """A check starts: the one before (finished, or cut short: its running step failed) is kept as "last"."""
    def start(data: Round) -> None:
        old = {key: value for key, value in data.items() if key != "last"}
        if old.get("startedAt") and not old.get("endedAt"):
            for step in old["steps"]:
                if step["state"] == "running":
                    step.update(state="failed", summary="stopped before it ended")
        fresh = new_round(at)
        fresh["steps"][0].update(state="running", startedAt=at)
        data.clear()
        data.update(fresh)
        if old.get("startedAt"):
            data["last"] = old
    update(state_dir, start)


def advance(state_dir: str, key: Optional[str], at: str, summary: str = "", lines: Iterable[Dict[str, Any]] = (),
            state: str = "done", prs: Optional[List[Round]] = None, extra: Optional[Round] = None) -> None:
    """The running step ends (`state`, with its seconds, `summary` and `lines`) and `key`, if any, starts. prs: each
    PR's line of what changed, kept for the whole check. extra: more to keep on the step (the read's repos)."""
    def move(data: Round) -> None:
        if not data.get("steps") or data.get("endedAt"):
            return
        step = running(data)
        if step:
            step.update(state=state, seconds=seconds(step["startedAt"], at), summary=summary, lines=list(lines),
                        **(extra or {}))
        if prs is not None:
            data["prs"] = prs
        if key:
            one(data, key).update(state="running", startedAt=at)
    update(state_dir, move)


def started(state_dir: str) -> Optional[str]:
    """When the check that runs (or ran last) started."""
    return files.read_json(path(state_dir)).get("startedAt")


def end(state_dir: str, at: str) -> None:
    """The check's steps are done (Jira's read may go on, in its own process)."""
    def stop(data: Round) -> None:
        if data.get("steps") and not data.get("endedAt"):
            data["endedAt"] = at
    update(state_dir, stop)


def jira_row(state_dir: str, claimed: str, state: str, summary: str, ended: Optional[str] = None,
             answer: bool = False) -> None:
    """The Jira row of the check that ran at `claimed`: running (the check's hook), or its answer, ended at `ended`
    (now). The answer is of the check that started before `claimed` (the read claims its try a moment after the
    check's hook ran): this check's, or the one before's ("last"); an older one's is dropped."""
    def put(data: Round) -> None:
        if not data.get("steps"):
            return
        found = data
        if answer:
            found = next((rnd for rnd in (data, data.get("last") or {}) if rnd.get("steps") and claimed >= rnd["startedAt"]), {})
            if not found or one(found, "jira")["state"] != "running":
                return
        step = one(found, "jira")
        step.update(state=state, summary=summary, startedAt=step.get("startedAt") or claimed)
        if state != "running":
            step["seconds"] = seconds(step["startedAt"], ended or clock.now())
    update(state_dir, put)


def settle(data: Round, now: datetime) -> Round:
    """A Jira row still running JIRA_WAIT s after the check's end: the read was not due, so it kept the last one."""
    ended = data.get("endedAt")
    step = next((step for step in data.get("steps", []) if step["key"] == "jira"), None)
    if step and step["state"] == "running" and ended and (clock.since(ended, now) or 0) >= JIRA_WAIT:
        step.update(state="skipped", summary="kept the last read")
    return data


def shown(state_dir: str, now: datetime) -> Round:
    """The file for the page: this check and the last, {} before the first."""
    data = files.read_json(path(state_dir))
    if not data.get("steps"):
        return {}
    settle(data, now)
    if isinstance(data.get("last"), dict):
        settle(data["last"], now)
    return data
