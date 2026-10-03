"""What's new: the CHANGELOG.md sections a page shows, and the release it last showed.

GET /api/whatsnew answers from here: every release since the one last shown (after an update), one release (a
Recent or Activity row of an update), and the ones before any of them, a page at a time (Earlier releases). The release last shown is ui.json's whatsNewSeen (dashboard/looks.py),
written by What's new's Close; the page's own storage belongs to its port, which a restart may change.
"""
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import update  # noqa: E402

import looks  # noqa: E402

PAGE = 5                                               # Earlier releases: this many at a time
SINCE_MOST = 30                                        # after an update: at most this many; Earlier releases: the rest
TAIL = 65536                                           # actions.log's last bytes that last_seen reads
UPDATED = re.compile(r"^\S+ pr-watch (?:auto-)?updated (v\d+\.\d+\.\d+)\S* -> ")   # an actions.log line of an update


def sections_here():
    """(the sections of the running version's CHANGELOG.md, newest first; the release it runs, or "")."""
    if update.APP:
        return update.sections(update.read_file(os.path.join(update.REPO_DIR, "CHANGELOG.md"))), update.app_version()
    return update.changelog("HEAD"), update.version("HEAD")[1] or ""


def since(seen, entries, running):
    """Every section the running version brought since the release `seen` ("v1.2.0", or a checkout's "v1.2.0+3"),
    newest first, up to and with the running one (a checkout's "Unreleased" on top too). A `seen` that names no
    release: the running one's only."""
    named = re.match(r"^(v\d+\.\d+\.\d+)", seen or "")
    if not named:                                      # the running one's (a checkout: its newest section)
        return ([entry for entry in entries if entry["version"] == running] if update.APP else [])[:1] or entries[:1]
    low = update.release_key(named.group(1))
    high = update.release_key(running) if update.RELEASE.match(running) else None

    def brought(entry):
        if not entry["version"]:
            return entry["title"] == "Unreleased" and not update.APP
        key = update.release_key(entry["version"])
        return low < key and (high is None or key <= high)
    return [entry for entry in entries if brought(entry)]


def at(version, entries, running=None):
    return [entry for entry in entries if entry["version"] == version][:1]


def before(title, entries, running=None):
    """Earlier releases: the sections after the one titled `title`, never "Unreleased"."""
    titles = [entry["title"] for entry in entries]
    start = titles.index(title) + 1 if title in titles else len(entries)
    return [entry for entry in entries[start:] if entry["title"] != "Unreleased"]


# GET /api/whatsnew's question: (its sections, at most this many of them)
ASKS = {"since": (since, SINCE_MOST), "at": (at, 1), "before": (before, PAGE)}


def answer(query):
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


def last_seen(state_dir):
    """The release What's new last showed: ui.json's whatsNewSeen; none kept, the release the last update in
    actions.log came from (an install from before it was kept); else None: nothing to show."""
    kept = looks.read(state_dir).get("whatsNewSeen")
    if kept:
        return kept
    try:
        with open(os.path.join(state_dir, "actions.log"), "rb") as log:
            log.seek(max(0, os.fstat(log.fileno()).st_size - TAIL))   # its end only: read on every status
            lines = log.read().decode("utf-8", "replace").splitlines()
    except OSError:
        return None
    found = next((UPDATED.match(line) for line in reversed(lines) if UPDATED.match(line)), None)
    return found.group(1) if found else None
