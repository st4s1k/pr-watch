"""What's new: the CHANGELOG.md sections a page shows, and the release it last showed.

GET /api/whatsnew (the host's routes point) answers from here: every release since the one last shown (after an
update), one release (a Recent or Activity row of an update), and the ones before any of them, a page at a time
(Earlier releases). The release last shown is the page's look (ui.json's whatsNewSeen), which the top gives
(Top.whats_new_seen), written by What's new's Close; the page's own storage belongs to its port, which a restart may
change."""
from __future__ import annotations

import os
import re
import sys
from typing import Any, Callable, Dict, Iterable, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.installed import APP  # noqa: E402
from logs import api as logs  # noqa: E402
from updates import appreleases, checkout  # noqa: E402
from updates.top import Top  # noqa: E402

PATH = "/api/whatsnew"
PAGE = 5                                               # Earlier releases: this many at a time
SINCE_MOST = 30                                        # after an update: at most this many; Earlier releases: the rest
TAIL = 65536                                           # actions.log's last bytes that last_seen reads
UPDATED = re.compile(r"^\S+ pr-watch (?:auto-)?updated (v\d+\.\d+\.\d+)\S* -> ")   # an actions.log line of an update
Entry = Dict[str, Any]                                 # a CHANGELOG.md section: notes.sections
Find = Callable[[Optional[str], List[Entry], str], List[Entry]]


def sections_here() -> Tuple[List[Entry], str]:
    """(the sections of the running version's CHANGELOG.md, newest first; the release it runs, or "")."""
    if APP:
        return appreleases.own_changelog(), appreleases.app_version()
    return checkout.changelog("HEAD"), checkout.version("HEAD")[1] or ""


def since(seen: Optional[str], entries: List[Entry], running: str) -> List[Entry]:
    """Every section the running version brought since the release `seen` ("v1.2.0", or a checkout's "v1.2.0+3"),
    newest first, up to and with the running one (a checkout's "Unreleased" on top too). A `seen` that names no
    release: the running one's only."""
    named = re.match(r"^(v\d+\.\d+\.\d+)", seen or "")
    if not named:                                      # the running one's (a checkout: its newest section)
        return ([entry for entry in entries if entry["version"] == running] if APP else [])[:1] or entries[:1]
    low = checkout.release_key(named.group(1))
    high = checkout.release_key(running) if checkout.RELEASE.match(running) else None

    def brought(entry: Entry) -> bool:
        if not entry["version"]:
            return entry["title"] == "Unreleased" and not APP
        key = checkout.release_key(entry["version"])
        return low < key and (high is None or key <= high)
    return [entry for entry in entries if brought(entry)]


def at(version: Optional[str], entries: List[Entry], running: str = "") -> List[Entry]:
    return [entry for entry in entries if entry["version"] == version][:1]


def before(title: Optional[str], entries: List[Entry], running: str = "") -> List[Entry]:
    """Earlier releases: the sections after the one titled `title`, never "Unreleased"."""
    titles = [entry["title"] for entry in entries]
    start = titles.index(title) + 1 if title in titles else len(entries)
    return [entry for entry in entries[start:] if entry["title"] != "Unreleased"]


# GET /api/whatsnew's question: (its sections, at most this many of them)
ASKS: Dict[str, Tuple[Find, int]] = {"since": (since, SINCE_MOST), "at": (at, 1), "before": (before, PAGE)}


def answer(query: Dict[str, str]) -> Dict[str, Any]:
    """GET /api/whatsnew {since | at | before: <a version, or a section's title>}: {ok, entries, more}; more says
    Earlier releases has something after the last entry. The version button's own entry comes with /api/status."""
    asked = [key for key in ASKS if key in query]
    if not asked:
        return {"ok": False, "entries": [], "more": False, "message": "ask since, at or before"}
    find, most = ASKS[asked[0]]
    try:
        entries, running = sections_here()
        shown = find(query[asked[0]], entries, running)[:most]
        return {"ok": True, "entries": shown, "more": bool(shown and before(shown[-1]["title"], entries))}
    except Exception as failure:                       # e.g. not a git checkout: the page says so
        return {"ok": False, "entries": [], "more": False, "message": str(failure)[:200]}


def route(query: Dict[str, List[str]], state_dir: str) -> Tuple[int, Dict[str, Any]]:
    """GET /api/whatsnew on the host, its query as the server parses it (a list per key: the first counts)."""
    return 200, answer({key: values[0] for key, values in query.items()})


def updated_in(lines: Iterable[str]) -> Optional[str]:
    """The release the last update line of `lines` (oldest first) came from, or None."""
    found = next((UPDATED.match(line) for line in reversed(list(lines)) if UPDATED.match(line)), None)
    return found.group(1) if found else None


def last_seen(top: Top, state_dir: str) -> Optional[str]:
    """The release What's new last showed: the page's (the top's whats_new_seen); none kept, the release the last
    update in actions.log came from (an install from before it was kept): today's end, else its kept days; else
    None: nothing to show."""
    kept = top.whats_new_seen(state_dir)
    if kept:
        return kept
    try:
        with open(os.path.join(state_dir, "actions.log"), "rb") as log:
            log.seek(max(0, os.fstat(log.fileno()).st_size - TAIL))   # its end only: read on every status
            lines = log.read().decode("utf-8", "replace").splitlines()
    except OSError:
        lines = []
    return updated_in(lines) or updated_in(logs.read_past(state_dir, "actions.log", logs.KEEP_DAYS, clock.clock().astimezone().date()))
