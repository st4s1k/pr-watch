"""The files the event stream (stream.py) watches, and what kind of change each one is for the pages.

Only what the watcher, a review session or another page writes, or a file a read of /api/status writes only when
something changed (the threads and the telling of your sessions: bin/thread/, bin/devtell.py), or each read would
announce the next one. The cards come from the watcher's check (bin/cardread.py):
the page draws them the moment it writes them. A folder stands for the files written whole in it (a rename moves
its time).
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import background  # noqa: E402
import cardread  # noqa: E402
import devtell  # noqa: E402
import looks  # noqa: E402
import preparing  # noqa: E402
from core import checkround, log  # noqa: E402
from failingchecks import record as failingchecks_record  # noqa: E402
from myprs import autofix  # noqa: E402
from rebase import conflictrecord, results as rebase_results  # noqa: E402
from reviews import api as reviews, privaterecord  # noqa: E402
from thread import record as thread_record  # noqa: E402
from updates import state as update_state  # noqa: E402
from merged import api as merged_api  # noqa: E402
from teamcomments import api as teamcomments_api  # noqa: E402
from waits import api as waits_api  # noqa: E402
import prwatch  # noqa: E402


def state_files():
    """((file or folder in the state folder, the kind of its change)): each name is its owner's own."""
    return (
        (prwatch.ERRORS_FILE, "errors"),
        (update_state.FILE, "update"),
        (prwatch.HEALTH_FILE, "health"),
        (checkround.LAST, "health"),                      # a check started
        (prwatch.DONE_FILE, "health"),                    # a check ended
        (prwatch.CHECK_NOW_FILE, "health"),
        (prwatch.OFF_FILE, "health"),
        (prwatch.PAUSE_NOTE, "health"),
        (prwatch.NO_NOTIFY_FILE, "health"),
        (cardread.FILE, "pr"),                            # a check read the cards
        (log.EVENTS, "pr"),
        (log.ACTIONS, "pr"),
        (prwatch.COUNT_FILE, "pr"),
        (prwatch.AT_ONCE_FILE, "pr"),
        (prwatch.REVIEW_FOLDER, "pr"),                    # the marks of the passes
        (prwatch.CLAIMS_FOLDER, "pr"),
        (privaterecord.FOLDER, "pr"),
        (rebase_results.FOLDER, "pr"),
        (conflictrecord.FOLDER, "pr"),
        (failingchecks_record.FOLDER, "pr"),              # what a failing-check pass found (bin/checkpass.py)
        (merged_api.FOLDER, "pr"),                        # the merged PRs read, a card removed (bin/merged/)
        (teamcomments_api.FOLDER, "pr"),                  # teammates' comments read, one marked (bin/teamcomments/)
        (autofix.FILE, "pr"),                             # a PR's own Auto-fix, flipped in another page
        (waits_api.FILE, "pr"),                           # a story's wait mark set or cleared (bin/waitmark.py)
        (thread_record.FILE, "pr"),                       # what your session and the review said (bin/thread/)
        (devtell.FILE, "pr"),                             # what came of a message to your session (bin/devtell.py)
        (looks.FILE, "ui"),                               # the theme, picked in another page
    )


def background_files():
    """((file in the background folder, the kind of its change)): a pass started or ended, the line, the starts."""
    return (
        (reviews.SESSIONS, "pr"),
        (reviews.QUEUE, "pr"),
        (preparing.FILE, "pr"),                           # the start step gets a PR's code: its card's Get code
        (reviews.FAILING, "pr"),
    )


def sources(config):
    """{path: kind}: the state folder's files above, config.json, and the status files of the passes that run (the
    reviewing cards' steps, "session")."""
    state = config["state_dir"]
    found = {os.path.join(state, name): kind for name, kind in state_files()}
    found.update({reviews.home(config, name): kind for name, kind in background_files()})
    found[prwatch.config_path()] = "config"
    for name, record in background.load(reviews.home(config, reviews.SESSIONS), {}).items():
        if isinstance(record, dict) and not record.get("passEndedAt"):
            status = background.home(config, name, "status")
            found[status] = found[status + reviews.STEPS_SUFFIX] = "session"
    return found
