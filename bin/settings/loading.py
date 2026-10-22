"""config.json read: where it is, as saved, and with the defaults filled in. The config file is $PR_WATCH_CONFIG, or
config.json next to this repo's bin/ folder; in the desktop app it is ~/Library/Application Support/PR Watch/
config.json (core/installed.py). The host's config() is wired to settings_or_defaults() (prwatch.HOST): every feature
reads the config through it. The functions that fill in the defaults take the host first: each feature's block
comes from the host's settings point."""
from __future__ import annotations

import json
import os
import sys
from typing import Any, Dict, Optional, Tuple, Union

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from core.watcherjob import loaded_job_writing  # noqa: E402
from core.installed import APP, APP_SUPPORT, REPO_DIR  # noqa: E402
from settings.defaults import AUTO_DEFAULTS, DEFAULTS  # noqa: E402
from settings.hours import hhmm, hours_of, hours_on  # noqa: E402
from settings.rules import RULE_KEYS  # noqa: E402

PATH_KEYS = ("state_dir", "tickets_dir")
SETUP_HINT = ("open PR Watch: its setup page writes it" if APP else
              "double-click \"Install PR Watch.command\", or ./install.sh in a terminal")


def config_path() -> str:
    """The config file this copy reads (also before it exists): $PR_WATCH_CONFIG; else, for a checkout with no
    watcher of its own, the config of the loaded watcher that writes the state folder its own config names (so
    status and switches say what runs); else its default."""
    named = os.environ.get("PR_WATCH_CONFIG")
    if named:
        return os.path.expanduser(named)
    default = os.path.join(APP_SUPPORT if APP else REPO_DIR, "config.json")
    return watching_config(default) or default


_watching: Dict[str, Optional[str]] = {}


def watching_config(own: str) -> Optional[str]:
    """The config of the loaded watcher that writes the state folder of the config at `own`, when that copy has no
    watcher of its own; None for the app, or no such watcher. Asked once per process."""
    if APP:
        return None
    if own not in _watching:
        found = None
        try:
            with open(own) as source:
                raw = json.load(source)
            job = loaded_job_writing(raw.get("state_dir") or DEFAULTS["state_dir"], raw.get("label") or DEFAULTS["label"])
            found = os.path.expanduser(job["config"]) if job else None
        except (OSError, ValueError, AttributeError):
            pass
        _watching[own] = found
    return _watching[own]


def read_raw() -> Any:
    """config.json as saved; raises OSError when it is not there, ValueError when it does not parse."""
    with open(config_path()) as source:
        return json.load(source)


def load(host: Host, allow_missing: bool = False) -> Dict[str, Any]:
    """The config with defaults filled in. allow_missing: no config file yet (the setup wizard) gives the defaults.
    One that does not parse raises, except under PR_WATCH_ANY_CONFIG=1 (uninstall.sh: it must stop everything all
    the same), which gives last_good()."""
    path = config_path()
    try:
        with open(path) as source:
            raw = json.load(source)
    except OSError:
        if not allow_missing:
            sys.exit(f"pr-watch: no config at {path}. Run the setup: {SETUP_HINT}.")
        raw = {}
    except ValueError:
        if os.environ.get("PR_WATCH_ANY_CONFIG") != "1":
            raise
        return last_good(host)
    if not isinstance(raw, dict) and os.environ.get("PR_WATCH_ANY_CONFIG") == "1":
        return last_good(host)
    return expand(host, raw)


def last_good(host: Host) -> Dict[str, Any]:
    """The settings to go on with while config.json does not read (a typo by hand): the version before the last
    save (config.json.bak) when it reads, else the defaults. Its label and state folder are the ones most likely in
    use. Never raises."""
    try:
        with open(config_path() + ".bak") as source:
            raw = json.load(source)
        if isinstance(raw, dict):
            return expand(host, raw)
    except Exception:
        pass
    return expand(host, {})


def settings_or_defaults(host: Host) -> Dict[str, Any]:
    """The config, or last_good() when config.json cannot be read (reporting that must still work)."""
    try:
        return load(host, allow_missing=True)
    except Exception:
        return last_good(host)


def config_broken(host: Host) -> Optional[str]:
    """What keeps config.json from being read, in one line ("config.json does not parse: line 12: Expecting ','
    delimiter"); None when it reads, or when there is none yet."""
    try:
        raw = read_raw()
    except FileNotFoundError:
        return None
    except json.JSONDecodeError as failure:
        return f"config.json does not parse: line {failure.lineno}: {failure.msg}"
    except (OSError, ValueError) as failure:
        return f"config.json cannot be read: {one_line(failure, 160)}"
    if not isinstance(raw, dict):
        return "config.json is not a JSON object"
    try:
        expand(host, raw)
    except Exception as failure:                        # a shape Settings never writes
        return f"config.json cannot be read: {one_line(failure, 160)}"
    return None


def expand(host: Host, raw: Dict[str, Any]) -> Dict[str, Any]:
    """A raw config (as saved) with the defaults filled in, paths expanded and every repo entry complete. A key left
    out, null or empty takes its default, as in the dashboard's Settings."""
    raw = {key: value for key, value in raw.items() if not key.startswith("_")   # "_help" and friends
           and value not in (None, "")}
    config = dict(DEFAULTS, **raw)
    for key in PATH_KEYS:
        config[key] = os.path.expanduser(config[key])
    config["reference_repos"] = [os.path.expanduser(path) for path in config["reference_repos"]]
    review = {key: value for key, value in (config["auto_review"] or {}).items()
              if value is not None and key != "hours"}  # the working hours before they were the whole checker's
    config["auto_review"] = dict(AUTO_DEFAULTS, **review)
    config["working_hours"] = dict({end: hhmm(hours_of(raw).get(end)) or DEFAULTS["working_hours"][end]
                                    for end in ("from", "to")}, on=hours_on(raw))
    for key, defaults in host.settings().items():      # each feature's block: its defaults filled in
        given = config[key] if isinstance(config.get(key), dict) else {}
        config[key] = dict(defaults, **{name: value for name, value in given.items() if value not in (None, "")})
    config["repos"] = [repo_entry(config, entry) for entry in config["repos"]]
    rebasing = config["auto_rebase"] if isinstance(config["auto_rebase"], dict) else {}
    config["auto_rebase"] = {"on": rebasing.get("on") is True}
    return config


def reread(host: Host, config: Dict[str, Any], repo: Optional[Dict[str, Any]] = None
           ) -> Union[Dict[str, Any], Tuple[Dict[str, Any], Optional[Dict[str, Any]]]]:
    """`config` with its switches read again from config.json, as they are now: a check takes a while, and a switch
    may have changed since `config` was read. Only the switches: automatic review's settings, Auto-rebase, Merge, the
    working hours, the review level, Approve by itself, the groups and the rules, and each repo's Auto review and
    Auto-rebase check (a repo no longer there is left out); the rest (the state folder, a repo's names) stays as the
    cycle began with it. As it was when config.json does not read (gone, half written). With repo: (config, that
    repo's entry, by its name, or None when it is no longer watched)."""
    try:
        now = load(host)
    except (SystemExit, Exception):
        now = config
    switches = {entry["name"]: entry.get("auto_review", True) for entry in now["repos"]}
    own = {entry["name"]: {key: entry.get(key) for key in RULE_KEYS + ("auto_rebase",)} for entry in now["repos"]}
    kept = {key: now.get(key) for key in RULE_KEYS + ("groups", "rules", "auto_merge")}
    fresh = dict(config, auto_review=now["auto_review"], working_hours=now["working_hours"],
                 auto_rebase=now["auto_rebase"], **kept,
                 repos=[dict(entry, auto_review=switches[entry["name"]], **own[entry["name"]])
                        for entry in config["repos"] if entry["name"] in switches])
    if repo is None:
        return fresh
    return fresh, next((entry for entry in fresh["repos"] if entry["name"] == repo["name"]), None)


def repo_entry(config: Dict[str, Any], entry: Dict[str, Any]) -> Dict[str, Any]:
    """A repo with every optional field filled from the top level."""
    owner_repo = entry["repo"]
    return {
        "repo": owner_repo,
        "name": entry.get("name") or owner_repo.split("/")[-1],
        "host": entry.get("host") or config["github_host"],
        "me": entry.get("me") or config["me"],
        "auto_review": entry.get("auto_review", True),
        **{key: entry[key] for key in RULE_KEYS if entry.get(key) is not None},   # this repo's own review settings
        "folder": os.path.expanduser(entry["folder"]) if entry.get("folder") else None,   # the local clone, optional
        **({"auto_rebase": entry["auto_rebase"]} if isinstance(entry.get("auto_rebase"), dict) else {}),   # its check
    }
