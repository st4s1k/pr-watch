"""Every run of a PR on its own: <state_dir>/runs/<repo>/<pr>/<endedAt, ":" left out>.json, written once when a pass
ends or is stopped (save_end(): passend.py) and never rewritten. A run is its kind, head, times, outcome, count of
findings, steps with every row and, for a private review, its findings and the ticket's criteria. "What the review
did" lists them in its header and opens one (GET /api/runs). Kept while the PR is open or on the page (forget_gone());
past KEEP the oldest run without findings goes first."""
from __future__ import annotations

import os
import re
import shutil
import sys
from datetime import datetime
from typing import Any, Dict, List, Mapping, Optional, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from reviews import passcard, passloop, privaterecord, queue, records, steps  # noqa: E402
from reviews.ready import stamp  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

FOLDER = "runs"
KEEP = 200                                             # runs per PR: a disk guard (a run is 20 to 60 KB)
STOPPED_WHY = "stopped during this step"
NAME = re.compile(r"(?!\.)[\w.-]+")                    # not "." or "..": a name is a folder
Run = Dict[str, Any]


def folder(state_dir: str, repo: str, pr: Any) -> str:
    return os.path.join(state_dir, FOLDER, repo, str(int(pr)))


def file_name(at: str) -> str:
    return at.replace(":", "") + ".json"


def save(state_dir: str, repo: str, pr: Any, record: Run) -> None:
    """Writes a run once: a run already there is left as it is. Then trim()."""
    path = os.path.join(folder(state_dir, repo, pr), file_name(record["endedAt"]))
    if not os.path.exists(path):
        files.write_json(path, record)
    trim(os.path.dirname(path))


def trim(where: str) -> None:
    """Past KEEP runs: the oldest without findings go first, then the oldest."""
    names = sorted(name for name in os.listdir(where) if name.endswith(".json"))
    if len(names) <= KEEP:
        return
    clean = [name for name in names if not files.read_json(os.path.join(where, name)).get("findings")]
    for name in (clean + [name for name in names if name not in clean])[:len(names) - KEEP]:
        os.remove(os.path.join(where, name))


def stopped_steps(status: str) -> Mapping[str, Any]:
    """A stopped pass's steps so far, the one it was on skipped with why, and its rows: {steps, did}."""
    card = passcard.progress(status) or {}
    return {"steps": [dict(step, state="skipped", why=STOPPED_WHY, actions=None) if step["state"] == "working" else step
                      for step in card.get("steps") or []],
            "did": card.get("did") or []}


def finding_count(config: Dict[str, Any], record: Dict[str, Any], status: str, head: Optional[str]) -> Tuple[int, List[Any], List[Any]]:
    """(count, the findings of a private review, its criteria): a private review's record when it is of this head;
    on another's PR the comments the pass's end counted, and no list."""
    if record.get("private"):
        kept = privaterecord.read(config, record["repo"], record["pr"]) or {}
        found = kept.get("findings") if head and str(kept.get("head") or "").startswith(head) else None
        found = found if isinstance(found, list) else []
        criteria = kept.get("acs")
        return len(found), found, criteria if found and isinstance(criteria, list) else []
    comments = passloop.pass_record(status).get("comments")
    return (comments if isinstance(comments, int) and not isinstance(comments, bool) else 0), [], []


def built(config: Dict[str, Any], record: Dict[str, Any], stopped: bool, now: str) -> Run:
    """The run a sessions.json record is: stopped (its steps so far) or finished (the steps review-status.py --final
    kept)."""
    status = passloop.status_path(config, record["repo"], record["pr"])
    head = str(record.get("head") or "")[:7] or None
    short = shortpasses.kind(record)
    done = None if stopped else passcard.reviewed(status, record)
    kept = dict(stopped_steps(status), title="stopped") if stopped else {
        key: done[key] if done else empty for key, empty in (("title", ""), ("steps", []), ("did", []))}
    count, found, criteria = (0, [], []) if stopped else finding_count(config, record, status, head)
    if stopped:
        outcome, tone = "stopped", "red"
    elif count:
        outcome, tone = steps.plural(count, "finding"), "amber"
    else:
        outcome, tone = (queue.noun(record) if short else "nothing new"), "green"
    return {"kind": short or ("private" if record.get("private") else record.get("kind") or "full"), "head": head,
            "startedAt": record.get("startedAt"), "endedAt": now if stopped else record.get("passEndedAt") or now,
            "outcome": outcome, "tone": tone, "findings": count, "found": found, "criteria": criteria, **kept}


def save_end(config: Dict[str, Any], record: Dict[str, Any], stopped: bool = False,
             now: Optional[datetime] = None) -> None:
    """A pass's run saved at its end (or its stop). Never raises: the pass's end matters more than its record."""
    try:
        save(config["state_dir"], record["repo"], record["pr"],
             built(config, record, stopped, stamp(now) if now else clock.now()))
    except Exception:
        pass


def listed(state_dir: str, repo: str, pr: Any) -> List[Run]:
    """A PR's runs, newest first: [{at, head, outcome, tone, findings, kind}]."""
    where = folder(state_dir, repo, pr)
    names = sorted((name for name in os.listdir(where) if name.endswith(".json")), reverse=True) \
        if os.path.isdir(where) else []
    found = [files.read_json(os.path.join(where, name)) for name in names]
    return [{"at": run["endedAt"], "head": run.get("head"), "outcome": run.get("outcome"), "tone": run.get("tone"),
             "findings": run.get("findings") or 0, "kind": run.get("kind")} for run in found if run.get("endedAt")]


def one(state_dir: str, repo: str, pr: Any, at: str) -> Optional[Run]:
    """The whole run that ended at `at`, or None."""
    return files.read_json(os.path.join(folder(state_dir, repo, pr), file_name(at))) or None


def forget(state_dir: str, repo: str, kept: Set[int]) -> None:
    """Drops the runs of every PR of the repo but those in `kept` (numbers)."""
    where = os.path.join(state_dir, FOLDER, repo)
    for name in os.listdir(where) if os.path.isdir(where) else []:
        if name.isdigit() and int(name) not in kept:
            shutil.rmtree(os.path.join(where, name), ignore_errors=True)


def forget_gone(state_dir: str, repos: List[Dict[str, Any]], merged: Mapping[str, Any]) -> None:
    """The runs and the review folders (background/<review>/) of the PRs no longer open and not on the Merged list,
    in each repo read well (threadcarry.forget's filter: not one with an error, a stale read or a wait)."""
    on_page = [pr for key in ("prs", "mine") for pr in merged.get(key) or []]
    for repo in repos:
        if repo.get("error") or repo.get("stale") or repo.get("waiting") or "mine" not in repo:
            continue
        open_now = {pr["number"] for pr in (repo.get("prs") or []) + (repo.get("mine") or [])}
        kept = open_now | {pr["number"] for pr in on_page if pr.get("repo") == repo["name"]}
        forget(state_dir, repo["name"], kept)
        records.forget_folders(state_dir, repo["name"], kept)


def route(query: Mapping[str, List[str]], state_dir: str) -> Tuple[int, Dict[str, Any]]:
    """GET /api/runs?repo=&pr=: {"runs": listed()}; with &at=<a run's end>: {"run": one()}, or 404. 400 for a name
    that is not one."""
    repo, pr, at = ((query.get(key) or [""])[0] for key in ("repo", "pr", "at"))
    if not NAME.fullmatch(repo) or not re.fullmatch(r"[0-9]+", pr):
        return 400, {"ok": False, "message": "no such repo or PR"}
    if not at:
        return 200, {"runs": listed(state_dir, repo, pr)}
    try:
        at = datetime.strptime(at, clock.STAMP).strftime(clock.STAMP)
    except ValueError:
        return 400, {"ok": False, "message": "no such time"}
    found = one(state_dir, repo, pr, at)
    return (200, {"run": found}) if found else (404, {"ok": False, "message": "no such run"})


ROUTES = {("GET", "/api/runs"): route}
