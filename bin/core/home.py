"""Where PR Watch keeps its settings and its state: ~/.pr-watch, config.json and the state files in one folder, for
the app and a checkout alike. This is the one place that names them: every reader asks here. $PR_WATCH_CONFIG only
overrides it (a second copy on one Mac, the tests): its file is the config, its folder the state. An install not yet
moved runs on its old places (core/movehome.py)."""
from __future__ import annotations

import os
import sys
from typing import Optional
from xml.sax.saxutils import escape

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import movehome  # noqa: E402


def override() -> Optional[str]:
    """The config file $PR_WATCH_CONFIG names, or None."""
    named = os.environ.get("PR_WATCH_CONFIG")
    return os.path.abspath(os.path.expanduser(named)) if named else None


def default_config() -> str:
    return os.path.join(os.path.expanduser("~"), ".pr-watch", "config.json")


def config_path() -> str:
    """The config file this copy reads (also before it exists): the override, else ~/.pr-watch/config.json; while that
    is not there and an old config is, the old one."""
    named = override()
    if named:
        return named
    if os.path.exists(default_config()):
        return default_config()
    return movehome.old_config() or default_config()


def state_dir() -> str:
    """The state folder: the config file's own folder, or the old config's state folder while it is not moved."""
    path = config_path()
    return movehome.old_state(path) or os.path.dirname(path)


def explicit() -> Optional[str]:
    """The config file to pass on to what this install starts (the LaunchAgent, a session, the hook): None for the
    default, which everything finds by itself; an override, or an old config not yet moved, otherwise."""
    path = config_path()
    return None if path == default_config() else path


def plist_env() -> str:
    """The LaunchAgent's PR_WATCH_CONFIG entry (plist XML) when explicit() names one, else empty."""
    named = explicit()
    return f"<key>PR_WATCH_CONFIG</key><string>{escape(named)}</string>" if named else ""
