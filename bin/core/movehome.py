"""The places PR Watch kept its config and its state before ~/.pr-watch, the only file that names them: the config the
loaded watcher's LaunchAgent names in PR_WATCH_CONFIG, else the app's ~/Library/Application Support/PR Watch/
config.json, else the checkout's own config.json; the state folder is that config's state_dir. core/home.py asks it
while ~/.pr-watch/config.json is not there, so an install not yet moved runs as before."""
from __future__ import annotations

import json
import os
import sys
from typing import Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.installed import APP, REPO_DIR  # noqa: E402
from core.watcherjob import agents_dir, job_of, loaded  # noqa: E402

APP_SUPPORT = os.path.join(os.path.expanduser("~"), "Library", "Application Support", "PR Watch")
_found: Dict[str, Optional[str]] = {}


def old_config() -> Optional[str]:
    """The old config file this install still reads, or None. Asked once per process (it asks launchd)."""
    if "config" not in _found:
        _found["config"] = _loaded_watchers_config() or next(
            (path for path in (os.path.join(APP_SUPPORT, "config.json"), os.path.join(REPO_DIR, "config.json"))
             if os.path.isfile(path)), None)
    return _found["config"]


def _loaded_watchers_config() -> Optional[str]:
    """The config of the loaded pr-watch watcher whose plist names one that is there: this copy's own watcher first;
    a checkout without one reads another copy's (the app's), the app never reads a checkout's."""
    try:
        names = sorted(name for name in os.listdir(agents_dir()) if name.endswith(".plist"))
    except OSError:
        return None
    jobs = [(name, job_of(os.path.join(agents_dir(), name))) for name in names]
    own = [(name, job) for name, job in jobs if job and os.path.realpath(job["repoDir"]) == os.path.realpath(REPO_DIR)]
    others = [] if APP else [(name, job) for name, job in jobs if job and (name, job) not in own]
    for name, job in own + others:
        if job["config"] and os.path.isfile(os.path.expanduser(job["config"])) and loaded(job["label"] or name[:-6]):
            return os.path.expanduser(job["config"])
    return None


def old_state(config: str) -> Optional[str]:
    """The state folder that went with the old config file `config`, or None when `config` is no old one (its own
    folder is then the state). The app's config without a state_dir: Application Support/PR Watch/state; a
    checkout's own config.json: ~/.pr-watch. The loaded watcher's config, wherever it is: its state_dir, when it
    names one (a config a save wrote since names none: it is at home in its own folder)."""
    here = os.path.realpath(config)
    try:
        with open(config) as source:
            named = json.load(source).get("state_dir")
    except (OSError, ValueError, AttributeError):
        named = None
    named = os.path.expanduser(named) if named else None
    checkout_state = os.path.join(os.path.expanduser("~"), ".pr-watch")
    defaults = {os.path.realpath(os.path.join(APP_SUPPORT, "config.json")): os.path.join(APP_SUPPORT, "state"),
                os.path.realpath(os.path.join(REPO_DIR, "config.json")): checkout_state}
    if here in defaults:
        return named or defaults[here]
    old = old_config()
    return named if old and os.path.realpath(old) == here else None


def old_states(tickets_dir: Optional[str], current: str) -> List[str]:
    """The old state folders still on disk, but `current`: the state folder of each old config file that is there, the
    app's own Application Support/PR Watch/state and <tickets_dir>/.pr-watch (where state_dir pointed before the
    move). Real paths, sorted."""
    named = [old_state(path) for path in (os.path.join(APP_SUPPORT, "config.json"), os.path.join(REPO_DIR, "config.json"))
             if os.path.isfile(path)]
    named += [os.path.join(APP_SUPPORT, "state"), os.path.join(os.path.expanduser(tickets_dir), ".pr-watch")
              if tickets_dir else None]
    folders = {os.path.realpath(folder) for folder in named if folder and os.path.isdir(folder)}
    return sorted(folders - {os.path.realpath(current)})
