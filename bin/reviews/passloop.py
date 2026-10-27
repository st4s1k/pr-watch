"""A review pass's status file and the loop that keeps its lock and its card current (review-status.py): begun with the
pass (start-pass; self-start for a private review, with no lock), its finished steps saved at its end (--final),
stopped with it. What the status file and its sidecars say: steps.py; what the card shows of them: passcard.py."""
from __future__ import annotations

import glob
import json
import os
import signal
import subprocess
import sys
import time
from typing import Any, Dict, List, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import alive, clock, commands, files  # noqa: E402
from core.log import one_line  # noqa: E402
from reviews import records, steps  # noqa: E402

SCRIPT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "review-status.py")
SIDECARS = (".pass.json", ".steps.json", ".plan.json", steps.SKIPPED, ".workflows", ".agents.json", ".interval", ".log")
NO_LOCK = "-"                                          # no lock on the PR: the loop keeps the card's counts only


def status_path(config: Dict[str, Any], repo_name: str, number: int) -> str:
    """A pass's status file: the one a background session's prompt names, also for a pass a person runs."""
    return records.home(config, records.session_name(repo_name, number), "status")


def status_line(status: str) -> str:
    """What start-pass and self-start print of it, for the session."""
    return f"status file: {status} (line 1 \"<step> <what is happening>\", rewritten at every change)"


def session_folder(session: str) -> Optional[str]:
    """~/.claude/projects/<project>/<session>: its .jsonl log gives the lock its action counts. None when not found."""
    found = sorted(glob.glob(os.path.join(os.path.expanduser("~"), ".claude", "projects", "*", f"{session}.jsonl")))
    return found[-1][:-len(".jsonl")] if found else None


def status_args(repo: Mapping[str, Any], number: int, marker: str, status: str, folder: Optional[str]) -> List[str]:
    return [f"{repo['host']}/{repo['repo']}", str(number), str(marker), status] + ([folder] if folder else [])


def remove(*paths: str) -> None:
    """Removes these files; one that is not there is no fault."""
    for path in paths:
        try:
            os.remove(path)
        except OSError:
            pass


def pass_record(status: str) -> Dict[str, Any]:
    """What the pass's start kept of it ({session, repo, pr, head, marker, started, ...}: begin()) and its end's open
    comments ("comments": finish()), or {} (a loop a session started)."""
    try:
        with open(status + ".pass.json") as source:
            record = json.load(source)
        return record if isinstance(record, dict) else {}
    except (OSError, ValueError):
        return {}


def minutes_in(status: str) -> Optional[int]:
    """Whole minutes since the pass began (its record's "started"), for the lock's line of words; None for a loop a
    session started itself, or a pass an older version began."""
    seconds = clock.since(pass_record(status).get("started"), clock.clock())
    return None if seconds is None else max(0, int(seconds // 60))


def running(pid: int, group: bool) -> bool:
    """True while the process (or, with `group`, any process of its group) is there and not on its way out; a process
    ps cannot name is taken as there."""
    if not group:
        return alive.alive_pid(pid) is not False
    listed = commands.outside(["ps", "-axo", "pid=,pgid=,stat="], timeout=20).stdout
    for line in listed.splitlines():
        found = line.split()
        if len(found) == 3 and int(found[1]) == pid and not alive.ending(found[2]):
            return True
    return False


def stop_loops(status: str) -> int:
    """Stops the review-status.py loops that push this status file to a lock (never a --final), and waits until they
    and a gh call each may have started are gone, so none can land over the finished body. A loop start-pass started
    leads its own process group: the whole group goes. Returns how many loops there were."""
    listed = commands.outside(["ps", "-axo", "pid=,command="], timeout=20).stdout
    pids = []
    for line in listed.splitlines():
        pid, _, command = line.strip().partition(" ")
        if pid.isdigit() and "review-status.py" in command and f" {status} " in f"{command} " \
                and "--final" not in command.split():
            pids.append(int(pid))
    groups = []
    for pid in pids:
        try:
            if os.getpgid(pid) == pid:                    # its own group (start-pass): its gh call goes with it
                os.killpg(pid, signal.SIGTERM)
                groups.append(pid)
            else:                                         # a loop a session started itself: that process only
                os.kill(pid, signal.SIGTERM)
        except OSError:
            pass
    end = time.time() + 5
    while time.time() < end and any(running(pid, pid in groups) for pid in pids):
        time.sleep(0.05)
    return len(pids)


def begin(config: Dict[str, Any], repo: Mapping[str, Any], number: int, session: str, marker: str,
          skips: Mapping[str, Mapping[str, str]], record: Mapping[str, Any]) -> Tuple[str, str]:
    """A pass's first status and its loop, an older pass's on the PR gone first (its loop, status and sidecars): the
    first step it does not skip (`skips`: {step name: {"short", "why"}}), the loop detached, and <status>.pass.json
    (`record` with the marker, the loop's pid, the session's folder and when it began). Returns (status file, the
    loop's line)."""
    status = status_path(config, repo["name"], number)
    stop_loops(status)                                   # an older pass's loop on this file, if one was left
    remove(status, *(status + suffix for suffix in SIDECARS))
    steps.begin(status, skips)
    folder = session_folder(session)
    try:
        with open(status + ".log", "a") as log:
            loop = subprocess.Popen([sys.executable, SCRIPT] + status_args(repo, number, marker, status, folder),
                                    stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                                    start_new_session=True)
        said, pid = f"running (pid {loop.pid})" + ("" if folder else ", without action counts: no log of this "
                                                                     "session in ~/.claude/projects"), loop.pid
    except OSError as failure:
        said, pid = f"not started: {one_line(failure)}", None
    files.write_json(status + ".pass.json", dict(record, marker=marker, pid=pid, sessionDir=folder,
                                                 started=clock.clock().strftime(clock.STAMP)))
    return status, said


def finish(repo: Mapping[str, Any], number: int, marker: str, status: str, folder: Optional[str],
           comments: Optional[int] = None) -> str:
    """review-status.py --final: the finished lock pushed and the card's finished steps saved (with NO_LOCK, the steps
    only). `comments`: the review's open comments on the PR, kept in the pass's record for the finished lock's line
    (None: not known, left out). Returns its last line; raises RuntimeError with what failed."""
    if comments is not None:
        files.write_json(status + ".pass.json", dict(pass_record(status), comments=comments))
    final = subprocess.run([sys.executable, SCRIPT, "--final"] + status_args(repo, number, marker, status, folder),
                           capture_output=True, text=True, timeout=180)
    said = (final.stdout.strip() or final.stderr.strip()).splitlines()
    if final.returncode or not said:
        raise RuntimeError(said[-1] if said else "the PR is not open")
    return said[-1]


def keep_steps(repo: Mapping[str, Any], number: int, status: str, folder: Optional[str]) -> str:
    """--final with no lock: the card's finished steps saved. Returns what it said, or why not (never raises: nothing
    on GitHub waits for it)."""
    try:
        return finish(repo, number, NO_LOCK, status, folder)
    except Exception as failure:
        return f"steps not kept: {one_line(failure)}"


def end_private(config: Dict[str, Any], repo: Mapping[str, Any], number: int) -> str:
    """A private review's end (self-end): its loop stopped, its finished steps saved for the card, its status file
    gone. Returns what --final said, or why it did not (never raises: the findings are what matters)."""
    status = status_path(config, repo["name"], number)
    if not os.path.exists(status):
        return "no status file: no steps to keep"
    stop_loops(status)
    said = keep_steps(repo, number, status, pass_record(status).get("sessionDir"))
    drop_status(status)
    return said


def drop_status(status: str) -> None:
    """A pass's status file and its skipped steps gone at its end: its card shows no running step."""
    remove(status, status + steps.SKIPPED)


def stop(status: str) -> None:
    """A pass stopped before its end (Stop, its time limit, its session gone): its loop stopped and its status file
    gone, so its card shows no step."""
    stop_loops(status)
    remove(status)
