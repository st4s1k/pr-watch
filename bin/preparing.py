"""A queued PR whose pass is being prepared: the start step gets its code (the repo's first clone, or a fetch) and
starts the reviewer's session, before the pass's Lock step. The review's stages say so at "Get code"
(dashboard/ui/stageline/): "cloning the repo", "fetching 05cea1e", "starting the reviewer"; since look A only
Reviewing now draws the stages.

One PR at a time: the starts take turns (start.lock), so one file holds it, <state_dir>/background/preparing.json:
{"key": "api#7", "what": "clone" | "fetch" | "start", "at"}. background.start_next() writes it before each step and
clears it at its end; once the session runs, its card reads the rest from the pass (no step yet: the reviewer
starts). A mark older than STALE (a start step that died) is no mark. starting(): whether a start step runs now."""
import fcntl
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core.clock import STAMP, clock, parse_stamp  # noqa: E402
from core.files import write_json  # noqa: E402
import shortpass  # noqa: E402

CLONE, FETCH, START = "clone", "fetch", "start"
STALE = 15 * 60                                        # a first clone may take 10 min (background.checkout())


FILE = "preparing.json"                                 # in the background folder


def path(config, name=FILE):
    return os.path.join(config["state_dir"], "background", name)


def starting(config):
    """True while a start runs, a cycle's or Review now's: it holds start.lock, through a first clone or a fetch."""
    with open(path(config, "start.lock"), "w") as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return True
    return False


def mark(config, repo_name, entry, what):
    """The start step is at `what` (CLONE, FETCH or START) for the queue entry's PR; a short pass's (a failing check's,
    a conflict's) is no review: its PR's card says nothing of it."""
    if not shortpass.kind(entry):
        write_json(path(config), {"key": f"{repo_name}#{int(entry['pr'])}", "what": what, "at": clock().strftime(STAMP)})


def clear(config):
    try:
        os.remove(path(config))
    except FileNotFoundError:
        pass


def of(config, key):
    """{"preparing": {"what", "at"}} while the start step prepares the PR `key` ("api#7"), else {}: a queue entry's
    part (background.listing())."""
    try:
        with open(path(config)) as source:
            saved = json.load(source)
        fresh = (clock() - parse_stamp(saved["at"])).total_seconds() < STALE
        if saved["key"] == key and saved["what"] in (CLONE, FETCH, START) and fresh:
            return {"preparing": {"what": saved["what"], "at": saved["at"]}}
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        pass
    return {}
