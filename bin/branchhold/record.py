"""Who holds each PR's branch, <state_dir>/branchhold.json.

    {"<repo>#<PR>": {"job": "fixes", "at": "<stamp>", "asked": {"conflict": "<stamp>"}}}

job: the job that holds the branch now, since "at". asked: the jobs that found it held, and when: for a free branch, an
earlier job in ORDER that asked in the last ASKED minutes goes before a later one; the holder keeps what it holds."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.clock import STAMP, since  # noqa: E402
from thread.api import key_of  # noqa: E402

FILE = "branchhold.json"                               # in the state folder
ORDER = ("conflict", "rebase", "fixes", "check", "push")   # the jobs, first to last
LIMIT = 60                                             # minutes a hold lasts at most: a session that ended holds nothing
ASKED = 10                                             # minutes an earlier job's ask keeps the later ones waiting


def path(state_dir):
    return os.path.join(state_dir, FILE)


def of(state_dir, repo_name, number):
    return files.read_tables(path(state_dir)).get(key_of(repo_name, number)) or {}


def minutes(stamp, now):
    """Minutes from `stamp` to `now`; a stamp that does not read is long ago."""
    seconds = since(stamp, now)
    return float("inf") if seconds is None else seconds / 60


def holding(entry, now):
    """The job that holds the branch in this entry, "" once its hold lapsed (LIMIT) or when none does."""
    return entry.get("job") or "" if minutes(entry.get("at"), now) < LIMIT else ""


def take(state_dir, repo_name, number, job, now):
    """"" when `job` holds the branch now (it held it, or took it free), else the job that goes first: the holder, or,
    for a free branch, an earlier job that asked in the last ASKED minutes. The ask is kept for that rule. The job that
    holds the branch keeps it: an earlier job's ask never takes it away."""
    key = key_of(repo_name, number)
    with files.locked(path(state_dir)):
        data = files.read_tables(path(state_dir))
        entry = data.get(key) or {}
        holder, asked = holding(entry, now), dict(entry.get("asked") or {})
        if holder == job:
            return ""
        first = holder or next((one for one in ORDER[:ORDER.index(job)] if minutes(asked.get(one), now) < ASKED), "")
        if first:
            asked[job] = now.strftime(STAMP)
            kept = {**entry, "asked": asked}
        else:
            asked.pop(job, None)
            kept = {"job": job, "at": now.strftime(STAMP), "asked": asked}
        files.write_json(path(state_dir), {**data, key: {name: value for name, value in kept.items() if value}})
    return first


def give(state_dir, repo_name, number, job):
    """The branch given back by the job that holds it; nothing changes for any other."""
    key = key_of(repo_name, number)
    with files.locked(path(state_dir)):
        data = files.read_tables(path(state_dir))
        entry = data.get(key) or {}
        if entry.get("job") != job:
            return
        kept = {"asked": entry["asked"]} if entry.get("asked") else {}
        data.pop(key)
        files.write_json(path(state_dir), {**data, **({key: kept} if kept else {})})


def drop(state_dir, keys):
    """The entries of these PRs ("<repo>#<PR>": merged or closed) go. Returns the keys dropped."""
    return files.drop_keys(path(state_dir), keys)
