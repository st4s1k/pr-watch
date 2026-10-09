"""A background session's environment, as tmux new-session's -e pairs: its tmux name (PR_WATCH_BACKGROUND: its hook and
pr-watch's scripts know the session by it), the config, its PATH, no __pycache__ written into the app, and gh opening no
page in your browser (bin/ghbrowser.py). Used by each review and pass: bin/background.py (a start, a reopened session)
and bin/threadreview.py (a new session that answers yours)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ghbrowser  # noqa: E402
import prwatch  # noqa: E402

NO_BYTECODE = "PYTHONDONTWRITEBYTECODE=1"              # the scripts a session runs write no __pycache__ into the app


def pairs(name, path):
    """The -e pairs of the session `name` with the PATH `path` (bin/background.py's pane_path())."""
    return [part for value in (f"PR_WATCH_BACKGROUND={name}", f"PR_WATCH_CONFIG={prwatch.config_path()}",
                               f"PATH={path}", NO_BYTECODE, ghbrowser.NO_PAGE) for part in ("-e", value)]
