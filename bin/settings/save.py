"""Save itself: config.json written in one step, what changed in settings.log, then the host's save.done point (the
reviews take what a switch turned off stops off their queue). The keys are compared as the features read them: each
feature's save.compare hook gives its keys so (the reviews: a kind of review by the model and effort it runs with), so
a default written out by the first Save is no change. State_dir is not a setting: written() leaves it out. The functions
that read the features take the host first."""
from __future__ import annotations

import json
import os
import shutil
import sys
from typing import Any, Dict, List, Optional, Tuple, Union

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import home  # noqa: E402
from core.host import Host  # noqa: E402
from core.log import SETTINGS_LOG  # noqa: E402
from settings import switches  # noqa: E402
from settings.loading import config_path, expand, read_raw, repo_entry  # noqa: E402

Change = Tuple[str, Any, Any]                          # (key, old value, new value)


def save_config(host: Host, raw: Dict[str, Any], backup: bool = False, by: Optional[str] = None) -> None:
    """Writes config.json atomically; with backup, the previous version goes to config.json.bak first (one that does
    not parse to config.json.broken, so Undo last save never puts it back). What changed goes to settings.log, each
    key with its old and new value and who wrote it ("config changed: check_interval: 60 → 300,
    repos.web.auto_review: true → false (dashboard: Settings)"; by, else PR_WATCH_BY, else the script's name): the
    dashboard's Activity panel. Not to actions.log: a review session's Monitor wakes on each of its lines, and Recent
    lists them. Then the save.done point hears it."""
    path = config_path()
    os.makedirs(os.path.dirname(path), exist_ok=True)
    try:
        old = read_raw()
    except (OSError, ValueError):
        old = None
    if backup and os.path.exists(path) and old is None:  # does not parse: kept apart, .bak stays the last good one
        shutil.copyfile(path, path + ".broken")
    elif backup and os.path.exists(path):
        with open(path) as current, open(path + ".bak.tmp", "w") as bak:
            bak.write(current.read())
        os.replace(path + ".bak.tmp", path + ".bak")
    with open(path + ".tmp", "w") as out:
        json.dump(written(raw, path), out, indent=2)
        out.write("\n")
    os.replace(path + ".tmp", path)
    try:
        changed = changes(host, old, raw) if isinstance(old, dict) else []
    except Exception:                                   # a hand-edited old file: the save counts, the list does not
        changed = []
    if changed:
        by = by or os.environ.get("PR_WATCH_BY") or os.path.basename(sys.argv[0] or "") or "a script"
        config, said = expand(host, raw), ", ".join(change_text(*one) for one in changed)
        said = said if len(said) <= 900 else said[:899] + "…"   # the line's end (who) stays: lines stop at 1000
        host.log(config["state_dir"], f"config changed: {said} ({by})", SETTINGS_LOG)
        host.fire("save.done", config, changed)


def move_switches(host: Host, dry: bool = False) -> Optional[str]:
    """The update's one move of an older config.json to {"on": …} for every switch (switches.moved()), with the
    previous version in config.json.bak and one line in settings.log; None when nothing moves (so it runs once). dry:
    what it would do, nothing written."""
    raw = read_raw()
    found = switches.moves(raw)
    if not found:
        return None
    if dry:
        return "would move " + ", ".join(key for key, *_ in found) + " to {\"on\": …}"
    save_config(host, switches.moved(raw), backup=True, by="update")   # expand() reads both shapes alike: no line
    host.log(home.state_dir(), "config moved: " + ", ".join(change_text(*one) for one in found) + " (update)",
             SETTINGS_LOG)
    return "switches moved to {\"on\": …}"


def written(raw: Dict[str, Any], path: str) -> Dict[str, Any]:
    """`raw` as config.json keeps it: no state_dir, the state folder is the config's own (core/home.py). Except in an
    install not yet moved (core/movehome.py): its old state folder is named until the move."""
    kept = {key: value for key, value in raw.items() if key != "state_dir"}
    state = home.state_dir()
    return kept if state == os.path.dirname(path) else dict(kept, state_dir=state)


def config_changes(host: Host, old: Dict[str, Any], new: Dict[str, Any], values: bool = False
                   ) -> Union[List[str], List[Change]]:
    """The keys a save of config.json changes, compared as the features read them (a default written out is no
    change; a repo by its own keys): "check_interval", "repos.web added". values: (key, old value, new value) each
    instead (None, None for a repo added or removed)."""
    found = changes(host, old, new)
    return found if values else [key for key, *_ in found]


def changes(host: Host, old: Dict[str, Any], new: Dict[str, Any]) -> List[Change]:
    """config_changes() with values: each (key, old value, new value)."""
    (before, after), found = (as_read(host, expand(host, one)) for one in (old, new)), []

    def walk(one: Dict[str, Any], two: Dict[str, Any], path: str) -> None:
        for key in sorted(set(one) | set(two)):
            if key == "repos" and not path:
                continue
            if isinstance(one.get(key), dict) and isinstance(two.get(key), dict):
                walk(one[key], two[key], f"{path}{key}.")
            elif one.get(key) != two.get(key):
                found.append((path + key, one.get(key), two.get(key)))
    walk(before, after, "")
    own = {"github_host": None, "me": None}             # a repo's own keys: a new top-level "me" is one change
    olds = {repo["repo"]: repo for repo in (repo_entry(own, entry) for entry in old.get("repos") or [])}
    news = {repo["repo"]: repo for repo in (repo_entry(own, entry) for entry in new.get("repos") or [])}
    for full in sorted(set(olds) | set(news), key=lambda full: (news.get(full) or olds[full])["name"]):
        one, two = olds.get(full), news.get(full)
        if not one or not two:
            found.append((f"repos.{(two or olds[full])['name']} {'added' if two else 'removed'}", None, None))
            continue
        found += [(f"repos.{two['name']}.{field}", one.get(field), two.get(field))
                  for field in sorted(set(one) | set(two)) if one.get(field) != two.get(field)]   # also one that goes
    return found


def as_read(host: Host, config: Dict[str, Any]) -> Dict[str, Any]:
    """`config` (expand()ed) with each feature's keys as its parts read them: the save.compare hooks, in turn."""
    for hook in host.hooked("save.compare"):
        config = hook(config)
    return config


def change_text(key: str, old: Any, new: Any) -> str:
    """One change for settings.log: "repos.auth.auto_review: true → false", "repos.web added"."""
    if key.endswith((" added", " removed")):
        return key

    def shown(value: Any) -> str:
        text = json.dumps(value) if isinstance(value, (bool, list, dict)) or value is None else str(value)
        return text if len(text) <= 40 else text[:39] + "…"
    return f"{key}: {shown(old)} → {shown(new)}"
