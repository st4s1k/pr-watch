"""The reference repos (config "reference_repos": local git folders, e.g. an architecture repo or a shared library):
which they are, what the last syncs recorded in <state_dir>/refs.json, and their fetch. A fetch moves only
origin/<default branch>, never the work tree, the index, HEAD, a local branch, another remote branch, origin/HEAD, a
tag or FETCH_HEAD: the person may have their own work in those folders. git itself: core/git.py."""
from __future__ import annotations

import fcntl
import json
import os
import sys
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta
from typing import TYPE_CHECKING, Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import STAMP, parse_stamp, span  # noqa: E402
from core.files import read_json, write_json  # noqa: E402
from core.git import FETCH, ask_origin, fetchable, has, text  # noqa: E402

if TYPE_CHECKING:
    from core.host import Host

Record = Dict[str, Any]                                # one repo, as the last sync left it (blank())
STATE_FILE = "refs.json"
READS_FOLDER = "refs-reads"                            # <state_dir>/refs-reads/<session>.json: {repo: {path: commit}}
SOURCE = "reference repos"                             # in the Errors panel
OLD = timedelta(hours=1)                                # a read notes a last fetch older than this
# origin's default branch, asked of origin: the branch its HEAD names, and whether it has main or master
ASK_HEAD = ("ls-remote", "--symref", "origin", "HEAD", "refs/heads/main", "refs/heads/master")


# ---------- which repos, and what the last syncs recorded ----------

def folders(config: Dict[str, Any]) -> Dict[str, str]:
    """{folder: its name}, each configured folder once: the same folder written twice (or through a link) would fetch
    into the same refs at the same time."""
    paths: List[str] = []
    seen = set()
    for path in config["reference_repos"]:
        if os.path.realpath(path) not in seen:
            seen.add(os.path.realpath(path))
            paths.append(os.path.normpath(path))
    return {path: name_of(path, paths) for path in paths}


def name_of(path: str, paths: List[str]) -> str:
    """The folder's last part, or as many of its last parts as tell it from the others: team1/platform and
    team2/platform."""
    last = lambda folder, size: "/".join(folder.split("/")[-size:])   # noqa: E731
    for size in range(1, path.count("/") + 1):
        if not any(other != path and last(other, size) == last(path, size) for other in paths):
            return last(path, size)
    return path


def blank(path: str, name: str) -> Record:
    return {"name": name, "path": path, "branch": None, "sha": None, "fetchedAt": None, "error": None,
            "failedAt": None}


def state_path(config: Dict[str, Any]) -> str:
    return os.path.join(config["state_dir"], STATE_FILE)


def saved(config: Dict[str, Any]) -> Dict[str, Record]:
    """{folder: record} as the last syncs left them."""
    try:
        with open(state_path(config)) as source:
            data = json.load(source)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def status(config: Dict[str, Any]) -> List[Record]:
    """One record per configured repo, as the last sync left it: {name, path, branch, sha (the commit read),
    fetchedAt (the last good fetch), error, failedAt (the last failed one)}. Reads no git and no network."""
    known = saved(config)
    return [{**blank(path, name), **known.get(path, {}), "name": name} for path, name in folders(config).items()]


def find(config: Dict[str, Any], key: str) -> Tuple[str, str]:
    """(folder, name) of a configured repo, by its name or its path."""
    repos = folders(config)
    for path, name in repos.items():
        if key == name or os.path.normpath(os.path.expanduser(key)) == path:
            return path, name
    known = ", ".join(repos.values()) or "none (Settings → Reference repos)"
    raise RuntimeError(f"no reference repo {key}; known: {known}")


def reads_path(config: Dict[str, Any], session: str) -> str:
    return os.path.join(config["state_dir"], READS_FOLDER, session + ".json")


def reads_of(config: Dict[str, Any], session: str) -> Dict[str, Dict[str, str]]:
    """What the session `session` read of the reference repos, as reads.noted() kept it: {repo name: {path: the commit
    it was first read at}}; {} when it read none."""
    return read_json(reads_path(config, session))


def forget_reads(config: Dict[str, Any], session: str) -> None:
    """The session's reads go (a pass keeps them in its review's record, or starts again)."""
    try:
        os.remove(reads_path(config, session))
    except OSError:
        pass


def changed(config: Dict[str, Any], name: str, since: str, paths: List[str]) -> List[str]:
    """Of `paths`, those the repo's commit read (the last sync's) changed since the commit `since`. A `since` the folder
    does not have (a force-push on its main): every path, checked again and never missed."""
    folder, _ = find(config, name)
    commit = {**blank(folder, name), **saved(config).get(folder, {})}["sha"]
    if not commit:
        return []
    if not has(folder, since):
        return list(paths)
    listed = text(folder, "diff", "--name-only", "-z", since, commit).split("\0")
    return [one for one in paths if one in listed]


# ---------- a record in words ----------

def as_of(record: Record) -> str:
    """"as of 2026-09-23 10:01 UTC" (its last good fetch), for what is read after a failed fetch."""
    stamp = record["fetchedAt"]
    return f"as of {stamp.replace('T', ' ')[:16]} UTC" if stamp else "as the folder has it (never fetched here)"


def ago(stamp: str, now: datetime) -> str:
    """"just now", "40 s ago", "5 min ago", "3 h ago", "2 d ago", "18 w ago" (as the dashboard says it)."""
    seconds = max(0, int((now - parse_stamp(stamp)).total_seconds()))
    if seconds < 10:
        return "just now"
    return f"{span(seconds)} ago"


# ---------- sync ----------

def readable(path: str) -> None:
    """Raises when this folder cannot be read: not there, or not the top of a git repo (a folder inside another repo
    would read that repo)."""
    if not os.path.isdir(path):
        raise RuntimeError("folder not found")
    try:
        inside = text(path, "rev-parse", "--show-prefix")
    except RuntimeError:
        raise RuntimeError("not a git repository") from None
    if inside:
        raise RuntimeError(f"not the top of a git repository (it is {inside.rstrip('/')} inside one)")


def origins_default(listed: bytes) -> str:
    """The default branch in origin's answer to ASK_HEAD: the branch its HEAD names, else main, else master. Asked of
    origin each time: a folder keeps the origin/HEAD it was cloned with (origin may have moved to another since) or
    has none (made with git init + remote add)."""
    head, names = None, set()
    for row in listed.decode(errors="replace").splitlines():   # "ref: refs/heads/<b>\tHEAD", then "<sha>\t<ref>"s
        value, _, name = row.partition("\t")
        if name == "HEAD" and value.startswith("ref: refs/heads/"):
            head = value[len("ref: refs/heads/"):]
        names.add(name)
    if head:
        return head
    for branch in ("main", "master"):
        if f"refs/heads/{branch}" in names:
            return branch
    raise RuntimeError("default branch unknown: origin has no HEAD, main or master")


def default_branch(path: str, recorded: Optional[str] = None) -> str:
    """The branch the last sync recorded, else origin/HEAD's branch, else main, else master: the first one origin has
    here."""
    try:
        wanted = [text(path, "symbolic-ref", "--quiet", "refs/remotes/origin/HEAD")[len("refs/remotes/origin/"):]]
    except RuntimeError:                                   # a clone made without it, or a bare repo
        wanted = []
    for branch in ([recorded] if recorded else []) + wanted + ["main", "master"]:
        if has(path, f"refs/remotes/origin/{branch}"):
            return branch
    raise RuntimeError("origin has no main or master branch here")


def tip(path: str, branch: str) -> str:
    return text(path, "rev-parse", "--verify", f"refs/remotes/origin/{branch}^{{commit}}")


def sync_one(host: Host, path: str, name: str, before: Record) -> Record:
    """Fetches one repo and returns its new record; its "error" says what went wrong, in words to show as they are.
    A failed fetch keeps the last good one as the commit read; a repo never fetched here reads what origin/<default
    branch> already has, if anything. A folder that cannot be read has no commit read."""
    now = host.clock().strftime(STAMP)
    try:
        readable(path)
    except (RuntimeError, OSError) as failure:
        return dict(blank(path, name), error=str(failure)[:200], failedAt=now)
    record = {**blank(path, name), **before, "name": name}
    try:
        url = fetchable(path)
        branch = origins_default(ask_origin(path, url, *ASK_HEAD))
        ask_origin(path, url, *FETCH, f"+refs/heads/{branch}:refs/remotes/origin/{branch}")
        return dict(record, branch=branch, sha=tip(path, branch), fetchedAt=now, error=None, failedAt=None)
    except (RuntimeError, OSError) as failure:
        record.update(error=str(failure)[:200], failedAt=now)
    if not record["sha"]:
        try:
            branch = default_branch(path)
            record.update(branch=branch, sha=tip(path, branch))
        except (RuntimeError, OSError):
            pass
    return record


def sync(host: Host, config: Dict[str, Any]) -> List[Record]:
    """Fetches every reference repo at once, records the results in <state_dir>/refs.json and returns them (as
    status does). One sync at a time: a review pass and the dashboard's Fetch now wait for each other. A failed
    fetch also goes to the host's report (the dashboard's Errors panel), marked recovered once a fetch works again."""
    repos = folders(config)
    if not repos:
        return []
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(state_path(config) + ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        known = saved(config)
        with ThreadPoolExecutor(max_workers=min(8, len(repos))) as pool:
            records = list(pool.map(lambda path: sync_one(host, path, repos[path], known.get(path, {})), repos))
        for record in records:                          # the Errors panel: each failure, and when it works again
            if record["error"]:                         # no commit to read at all is worse than an old one
                meanwhile = "Reviews read its last good fetch." if record["sha"] else "Reviews cannot read it."
                host.report(SOURCE, "warning" if record["sha"] else "error", f"{record['name']}: {record['error']}",
                            detail=record["path"], fix_hint=f"{meanwhile} Check the folder and its access to origin, "
                            "then ⚙ Settings → Reference repos → Fetch now.", state_dir=config["state_dir"],
                            repo=record["name"], recovers=True)
            elif (known.get(record["path"]) or {}).get("error"):
                host.recovered(SOURCE, f"{record['name']}: {known[record['path']]['error']}",
                               state_dir=config["state_dir"], repo=record["name"])
        known.update({record["path"]: record for record in records})
        write_json(state_path(config), known)
    return records
