"""The review sessions' side of an update: the jobs that run now, what Update does to them, and the links they call
pr-watch's scripts through, so an update can keep the version they started on. What a release changes, and the
running jobs in words, are the updates feature's (bin/updates/: releasefiles.py, jobwords.py).

A job is a background session (bin/background.py) while its pass runs (a review, a private review, a short pass)
and a review pass run by hand (its status loop, bin/review-status.py). An update that changes no job file installs
also while jobs run: the dashboard reads the sessions again from their own files. One that changes job files waits
while a job runs, or, pressed, installs and keeps the version the jobs started on.

Each background session calls pr-watch's scripts through a link of its own (link()):
<state_dir>/jobs/<its Claude Code session id>/<the app's or the checkout's folder name>, to the copy installed when
it started. An update that installs while jobs run copies the old version into <state_dir>/app-old/<version>/ first
and points the running sessions' links at it (keep()); a session that starts later gets a link to the new one.
prune(), at each turn of the sessions, takes away the links of the sessions that are gone, then the kept copies no
link points at. A pass's Stop is the top's (top.py: end()).
"""
from __future__ import annotations

import os
import shutil
import sys
from datetime import datetime
from typing import Any, Callable, Dict, Iterable, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import commands, installed as where  # noqa: E402
from core.installed import NOT_IN_COPY  # noqa: E402
from reviews import passcard, records  # noqa: E402
from reviews.top import Top  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

Job = Dict[str, Any]

JOBS, KEPT = "jobs", "app-old"                         # in the state folder: the sessions' links, the kept versions
SETTLE = 600                                           # a link this young is never pruned: its session may be starting


# ---------- the jobs that run ----------

def running(top: Top, config: Dict[str, Any]) -> List[Job]:
    """The jobs that run now, each {"pr": "api #212" (None: a review run by hand), "kind": "review" | "private review"
    | a short pass's ("conflict pass", "failing-check pass") | "recheck" (a pass typed into a session whose own pass is over, or a reopened one)
    | "review run by hand", "step": "step 4/6 Find" (a review's, once it has one) or None, "stop": [repo, PR] (a pass
    Stop can stop) or None, "kept": its scripts go through a link (keep() keeps them)}."""
    held = {**records.load(records.home(config, "reopened.json"), {}),
            **records.load(records.home(config, "sessions.json"), {})}
    by_id = {str(record.get("session")): record for record in held.values() if isinstance(record, dict)}
    jobs: List[Job] = []
    counted, unlinked = set(), 0
    for name, record in records.load(records.home(config, "sessions.json"), {}).items():
        if not isinstance(record, dict) or record.get("passEndedAt") or not record.get("repo"):
            continue
        kind = shortpasses.noun(record) or ("private review" if record.get("private") else "review")
        shown = passcard.progress(records.home(config, record.get("name") or name, "status")) \
            if kind == "review" else None
        linked = os.path.lexists(home(config, str(record.get("session"))))
        jobs.append(job(record, kind, f"step {shown['step']}/{shown['of']} {shown['name']}" if shown and shown["step"]
                        else None, [record["repo"], record["pr"]], linked))
        counted.add(str(record.get("session")))
        unlinked += kind == "review" and not linked
    loops = review_loops(commands.outside(["ps", "-Ao", "args="], timeout=20).stdout,
                         os.environ.get("PR_WATCH_REVIEW_PATTERN"),
                         [os.path.join(where.REPO_DIR, "bin"), home(config)])
    inside = home(config) + os.sep
    for loop in loops:                                # a pass through a session's link that sessions.json does not run
        session = loop.split(inside, 1)[1].split(os.sep, 1)[0] if inside in loop else None
        if session and session not in counted:
            counted.add(session)
            jobs.append(job(by_id.get(session) or {}, "recheck", None, None, True))
    if sum(inside not in loop for loop in loops) > unlinked:   # a pass of a session from before links: not by hand
        jobs.append({"pr": None, "kind": "review run by hand", "step": None, "stop": None, "kept": False})
    return jobs


def job(record: Dict[str, Any], kind: str, step: Optional[str], stop: Optional[List[Any]], kept: bool) -> Job:
    """A job of a session's `record` (sessions.json's or reopened.json's; {} when not found: "by hand")."""
    return {"pr": f"{record['repo']} #{record['pr']}" if record.get("repo") else None,
            "kind": kind if record.get("repo") else "review run by hand", "step": step, "stop": stop, "kept": kept}


def stop(top: Top, config: Dict[str, Any], jobs: List[Job]) -> List[Job]:
    """Update's "stop": each pass Stop can stop is stopped as its Stop does (the top's end()); returns the jobs that
    go on (a review run by hand)."""
    for one in jobs:
        if one["stop"]:
            top.end(config, one["stop"][0], int(one["stop"][1]), by="Update")
    return [one for one in jobs if not one["stop"]]


def review_loops(listing: str, pattern: Optional[str] = None, roots: Optional[List[str]] = None) -> List[str]:
    """The review status loops in a `ps -o args=` listing: Python running bin/review-status.py. Never a process
    that only names the script: a background session's claude and the tmux server that started it carry their
    prompt, which does, and tmux stays up all day (its timer session), so an update would wait forever.
    With `roots`: only a script inside one of those folders (this install's bin/, its state/jobs/): a sandbox copy of
    the script, as the tests start, never holds an update.
    With `pattern`: the processes whose command, its program without its folder, starts with it."""
    found = []
    for line in listing.splitlines():
        program, _, rest = line.strip().partition(" ")
        name = os.path.basename(program)
        if pattern:
            if f"{name} {rest}".startswith(pattern):
                found.append(line)
        elif name.lower().startswith("python") and "/bin/review-status.py" in rest and \
                (roots is None or any((" " + rest).find(" " + root.rstrip(os.sep) + os.sep) >= 0 for root in roots)):
            found.append(line)
    return found


# ---------- the sessions' links, and the versions kept for them ----------

def home(config: Dict[str, Any], *parts: str) -> str:
    return os.path.join(config["state_dir"], JOBS, *parts)


def point(path: str, target: str) -> None:
    """The link `path` to `target`, replaced in one step (a session may call through it right then)."""
    spare = path + ".new"
    if os.path.lexists(spare):
        os.remove(spare)
    os.symlink(target, spare)
    os.replace(spare, path)


def scripts(here: str) -> List[str]:
    """pr-watch's scripts a review session runs, in `here` (link()'s bin): watch-prs.py, review-status.py, refs.py and
    review-plan.py (the lock's questions). Its library reads go through libfile()."""
    return [os.path.join(here, name) for name in ("watch-prs.py", "review-status.py", "refs.py", "review-plan.py")]


def libfile(here: str) -> str:
    """prw in `here`: a review reads a file of a library the repo pins, in a package cache, with `prw libfile`."""
    return os.path.join(here, "prw")


def ctl(here: str) -> str:
    """pr-watch-ctl.sh in `here`: a review session reports a PR Watch problem it notices with its report."""
    return os.path.join(here, "pr-watch-ctl.sh")


def ctl_tools(here: str, spelled: Callable[[str], Iterable[str]], word: str = "") -> List[str]:
    """The allowed-list rules for `ctl(here) <word> …`, the path as `spelled` (bin/background.py) gives it: a review
    only its "report"; PR Watch's own fixer only pr-fix's words (bin/fixtools.py); a session it starts as one you open
    (bin/devhands.py) every command, no word, whatever your settings or a Claude Code version say."""
    return script_tools(ctl(here), spelled, word)


def script_tools(path: str, spelled: Callable[[str], Iterable[str]], word: str = "") -> List[str]:
    """The allowed-list rules for the script at `path`, as `spelled` gives it: with `word`, only that command of it."""
    return [f"Bash({start} {word} *)" if word else f"Bash({start} *)" for start in spelled(path)]


def installed() -> Tuple[str, str]:
    """(the folder a session's link points at: the app, or the checkout, and the pr-watch folder's part in it)."""
    return (where.APP, where.APP_PART) if where.APP else (where.REPO_DIR, "")


def link(config: Dict[str, Any], session: str) -> str:
    """The bin folder a session started (or reopened) now calls pr-watch's scripts in: through its link, to the copy
    installed now."""
    top, inside = installed()
    os.makedirs(home(config, session), exist_ok=True)
    path = home(config, session, os.path.basename(top))
    point(path, top)
    return os.path.join(path, inside, "bin") if inside else os.path.join(path, "bin")


def links(config: Dict[str, Any]) -> Dict[str, str]:
    """{link path: what it points at} of every session's link."""
    found = {}
    for session in sorted(os.listdir(home(config))) if os.path.isdir(home(config)) else []:
        folder = home(config, session)
        for name in os.listdir(folder) if os.path.isdir(folder) else []:
            path = os.path.join(folder, name)
            if os.path.islink(path) and not name.endswith(".new"):
                found[path] = os.readlink(path)
    return found


def keep(config: Dict[str, Any], version: str) -> str:
    """Before an update installs while jobs run: a copy of the installed version in <state_dir>/app-old/<version>/,
    and the links that point at the installed one pointed at that copy. Returns the copy's path."""
    top, _ = installed()
    copy = os.path.join(config["state_dir"], KEPT, version, os.path.basename(top))
    if not os.path.isdir(copy):
        shutil.rmtree(copy + ".part", ignore_errors=True)
        shutil.copytree(top, copy + ".part", symlinks=True, ignore=shutil.ignore_patterns(*NOT_IN_COPY))
        os.rename(copy + ".part", copy)
    for path, target in links(config).items():
        if os.path.realpath(target) == os.path.realpath(top):
            point(path, copy)
    return copy


def prune(config: Dict[str, Any], held: Iterable[Any], now: datetime) -> None:
    """The links of the sessions not in `held` (sessions.json's and reopened.json's), older than SETTLE at `now`
    (a datetime), removed; then each kept version no link points at, older than SETTLE too."""
    sessions = {record.get("session") for record in held if isinstance(record, dict)}
    for path in links(config):
        folder = os.path.dirname(path)
        if os.path.basename(folder) not in sessions and now.timestamp() - os.lstat(path).st_mtime > SETTLE:
            os.remove(path)
            shutil.rmtree(folder, ignore_errors=True)
    kept = os.path.join(config["state_dir"], KEPT)
    used = {os.path.realpath(target) for target in links(config).values()}
    for version in os.listdir(kept) if os.path.isdir(kept) else []:
        root = os.path.realpath(os.path.join(kept, version))
        young = now.timestamp() - os.lstat(root).st_mtime <= SETTLE   # keep() may be making it right now
        if not young and not any(target == root or target.startswith(root + os.sep) for target in used):
            shutil.rmtree(os.path.join(kept, version), ignore_errors=True)
