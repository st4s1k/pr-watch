"""Who opened each PR and their display names, kept in <state_dir>/authors.json for the cards and Recent.

The check's read of the cards (bin/cardread.py) writes it; the dashboard only reads it (Recent names the author of a
PR also after it closed). A reader sees the watcher's writes: the file is read again when it changed.

    {"names": {"<host>/<login>": {"name", "at"}}, "prs": [["<repo>#<n>", login]]}
"""
import json
import os
import sys
import threading

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import clock, files, github  # noqa: E402

FILE = "authors.json"
NAME_DAYS = 7                                        # a display name is read again after a week
NAME_RETRY = 3600                                    # a failed read: the login until then, then read again
PRS_KEPT = 1000                                      # Recent names the authors of this many PRs, closed ones too
cache = {"path": None, "stamp": None, "data": None, "failed": {}, "reading": {}}
lock = threading.Lock()


def stamp_of(path):
    try:
        found = os.stat(path)
        return found.st_mtime_ns, found.st_size
    except OSError:
        return None


def data(state_dir):
    """The name cache of this state folder (lock held): read again when another process wrote it."""
    path = os.path.join(state_dir, FILE)
    if cache["path"] != path or cache["stamp"] != stamp_of(path):
        try:
            with open(path) as saved:
                found = json.load(saved)
        except (OSError, ValueError):
            found = {}
        found = found if isinstance(found, dict) else {}
        names, prs = found.get("names"), found.get("prs")
        cache.update(path=path, stamp=stamp_of(path), failed={} if cache["path"] != path else cache["failed"], data={
            "names": {key: value for key, value in names.items() if isinstance(value, dict)} if isinstance(names, dict) else {},
            "prs": {pair[0]: pair[1] for pair in prs if isinstance(pair, list) and len(pair) == 2}
            if isinstance(prs, list) else {}})
    return cache["data"]


def save():
    try:
        kept = cache["data"]                          # the PRs as a list: oldest first also after a restart
        files.write_json(cache["path"], {"names": kept["names"], "prs": [list(pair) for pair in kept["prs"].items()]})
        cache["stamp"] = stamp_of(cache["path"])
    except OSError:
        pass


def name(state_dir, host, author):
    """The display name of a PR's author (gh pr list's author), or the login when they set none. gh pr list gives
    the name; when it does not (another gh), users/<login> is read once a week per login; two repos with the same
    author read it once. A bot has no user to read. A failed read shows the login (or the name read before) and tries
    again in an hour: only a name is missing, the card is complete without it, so it is not an error."""
    login = author["login"]
    key = f"{host}/{login}"
    if "name" in author or author.get("is_bot") or "/" in login:
        given = (author.get("name") or "").strip() or None
        with lock:
            known = data(state_dir)["names"].get(key)
            if not known or known.get("name") != given:
                data(state_dir)["names"][key] = {"name": given, "at": clock.clock().timestamp()}
                save()
        return given or login
    with lock:
        one = cache["reading"].setdefault(key, threading.Lock())
    with one:
        moment = clock.clock().timestamp()
        with lock:
            known = data(state_dir)["names"].get(key)
            known = known if isinstance(known, dict) else {}
            if known and moment - (known.get("at") or 0) < NAME_DAYS * 86400 \
                    or moment - cache["failed"].get(key, -NAME_RETRY) < NAME_RETRY:
                return known.get("name") or login
        try:
            read = (github.gh(host, "api", f"users/{login}", "--jq", "{name: .name}", timeout=20) or {}).get("name")
        except Exception:
            with lock:
                cache["failed"][key] = moment
            return known.get("name") or login
        read = read.strip() if isinstance(read, str) and read.strip() else None
        with lock:
            data(state_dir)["names"][key] = {"name": read, "at": moment}
            save()
        return read or login


def remember(state_dir, repo_name, prs):
    """Keeps who opened each PR, so Recent names the author also after the PR is closed."""
    with lock:
        kept = data(state_dir)["prs"]
        new = {f"{repo_name}#{pr['number']}": pr["author"]["login"] for pr in prs}
        if all(kept.get(key) == login for key, login in new.items()):
            return
        for key in new:
            kept.pop(key, None)
        kept.update(new)
        while len(kept) > PRS_KEPT:                  # the oldest go first (a dict keeps its order)
            kept.pop(next(iter(kept)))
        save()


def of_pr(state_dir, repo_name, number, host):
    """{"login", "name"} of a PR's author from the cache, without reading GitHub; None when unknown."""
    with lock:
        kept = data(state_dir)
        login = kept["prs"].get(f"{repo_name}#{number}")
        if not login:
            return None
        known = kept["names"].get(f"{host}/{login}")
        return {"login": login, "name": (known.get("name") if isinstance(known, dict) else None) or login}
