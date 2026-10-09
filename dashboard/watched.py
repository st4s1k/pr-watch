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
from merged import api as merged_api  # noqa: E402
from pulse import api as pulse_api  # noqa: E402
from teamcomments import api as teamcomments_api  # noqa: E402
import prwatch  # noqa: E402

STATE = (                                                 # in the state folder: the file, the kind of its change
    (prwatch.ERRORS_FILE, "errors"),
    ("update.json", "update"),
    (prwatch.HEALTH_FILE, "health"),
    (".pr-watchd.last", "health"),                        # a check started
    (prwatch.DONE_FILE, "health"),                        # a check ended
    (prwatch.CHECK_NOW_FILE, "health"),
    (prwatch.OFF_FILE, "health"),
    (prwatch.PAUSE_NOTE, "health"),
    (".pr-watchd.no-notify", "health"),
    (cardread.FILE, "pr"),                                # a check read the cards
    ("events.log", "pr"),
    ("actions.log", "pr"),
    ("review-count.json", "pr"),
    (prwatch.AT_ONCE_FILE, "pr"),
    ("review", "pr"),                                     # the marks of the passes
    ("claims", "pr"),
    ("self-review", "pr"),
    ("rebase", "pr"),
    ("conflicts", "pr"),
    ("failing-checks", "pr"),                             # what a failing-check pass found (bin/checkpass.py)
    (merged_api.FOLDER, "pr"),                            # the merged PRs read, a card removed (bin/merged/)
    (teamcomments_api.FOLDER, "pr"),                      # teammates' comments read, one marked (bin/teamcomments/)
    (pulse_api.LOG, "pulse"),                             # what moved: only the pulse page reads it (bin/pulse/)
    (os.path.join(pulse_api.FOLDER, pulse_api.VISIT), "pulse"),   # the dashboard looked at: the pulse page's "Since"
    ("autofix.json", "pr"),                               # a PR's own Auto-fix, flipped in another page
    ("talk.json", "pr"),                                  # what your session and the review said (bin/thread/)
    ("tell.json", "pr"),                                  # what came of a message to your session (bin/devtell.py)
    ("background/sessions.json", "pr"),                   # a pass started or ended
    ("background/queue.json", "pr"),
    ("background/preparing.json", "pr"),                  # the start step gets a PR's code: its card's Get code
    ("background/failing.json", "pr"),
    ("ui.json", "ui"),                                    # the theme, picked in another page
)


def sources(config):
    """{path: kind}: the state folder's files above, config.json, and the status files of the passes that run (the
    reviewing cards' steps, "session")."""
    state = config["state_dir"]
    found = {os.path.join(state, name): kind for name, kind in STATE}
    found[prwatch.config_path()] = "config"
    for name, record in background.load(background.home(config, "sessions.json"), {}).items():
        if isinstance(record, dict) and not record.get("passEndedAt"):
            status = background.home(config, name, "status")
            found[status] = found[status + ".steps.json"] = "session"
    return found
