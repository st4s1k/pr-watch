"""The Docker config of a session PR Watch starts in tmux. With `"credsStore": "desktop"` in ~/.docker/config.json,
every pull runs docker-credential-desktop, which reaches into Docker Desktop's app data, and macOS asks "tmux would
like to access data from other apps" (Allow does not stick: it asks again at each pull). A session gets its own
DOCKER_CONFIG, <state_dir>/docker, made from yours: no credsStore and no current context (DOCKER_HOST names the
context's endpoint instead). Saved logins (an `auths` entry or a `credHelpers`) are read from the keychain, where
Docker Desktop's helper writes them: `osxkeychain`. Jib reads ~/.docker/config.json whatever DOCKER_CONFIG says and
runs docker-credential-desktop from the PATH, so a session's PATH also starts with `<state_dir>/docker-bin`, whose
docker-credential-desktop forwards to osxkeychain. A session's DOCKER_CONFIG stays the session's: PR_WATCH_DOCKER_FROM
names your own folder, and what a session spawns (sessionenv.outside) or opens (the `open` stand-in beside the
helpers) gets yours back, so Docker Desktop and a tmux server it starts never keep a state folder as their Docker
config. No Docker folder: nothing changes."""
from __future__ import annotations

import hashlib
import os
import sys
from typing import Any, Dict, List, Mapping, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

DESKTOP = "desktop"                                    # the helper that asks
KEYCHAIN = "osxkeychain"                               # the macOS keychain helper: the same items, no app data
FOLDER = "docker"                                      # in the state folder: the sessions' DOCKER_CONFIG
BIN_FOLDER = "docker-bin"                              # in the state folder: the stand-in helpers, first on a session's PATH
APP_DATA_HELPERS = (DESKTOP,)                          # the helpers that read Docker Desktop's app data
DEFAULT_CONTEXT = "default"                            # the local socket: Docker's own default, no DOCKER_HOST needed
FROM = "PR_WATCH_DOCKER_FROM"                          # in a session: your Docker config folder, the one DOCKER_CONFIG replaced
OPEN_FROM = "PR_WATCH_OPEN"                            # tests only: the program the `open` stand-in runs (default /usr/bin/open)


def _home(home: Optional[str]) -> str:
    return home if home is not None else os.path.expanduser("~")


def source_dir(environ: Mapping[str, str], home: str) -> str:
    """Your Docker config folder: where a session says it came from (FROM), else DOCKER_CONFIG when you set it, else
    ~/.docker. A session's own folder is never the source."""
    return environ.get(FROM) or environ.get("DOCKER_CONFIG") or os.path.join(home, ".docker")


def restored(environ: Mapping[str, str], home: Optional[str] = None) -> Dict[str, str]:
    """`environ` with your Docker config back: a session (FROM set) loses FROM, and DOCKER_CONFIG is your folder, or
    unset when that is ~/.docker. Unchanged without FROM."""
    given = dict(environ)
    yours = given.pop(FROM, None)
    if yours is not None:
        if yours == os.path.join(_home(home), ".docker"):
            given.pop("DOCKER_CONFIG", None)
        else:
            given["DOCKER_CONFIG"] = yours
    return given


def has_logins(source: Dict[str, Any]) -> bool:
    """Whether `source` (your config.json) holds saved logins: an `auths` entry or a `credHelpers`."""
    return bool(source.get("auths") or source.get("credHelpers"))


def config_for(source: Dict[str, Any], folder: str) -> Dict[str, Any]:
    """The sessions' config.json from yours: no credsStore and no currentContext; with saved logins, the keychain
    helper instead of Docker Desktop's; `folder`'s cli-plugins (compose, buildx) still found."""
    config = {name: value for name, value in source.items() if name not in ("credsStore", "currentContext")}
    if has_logins(source):
        config["credsStore"] = KEYCHAIN
        helpers = source.get("credHelpers")
        if isinstance(helpers, dict):
            config["credHelpers"] = {host: KEYCHAIN if helper == DESKTOP else helper for host, helper in helpers.items()}
    plugins = source.get("cliPluginsExtraDirs")
    config["cliPluginsExtraDirs"] = [*(plugins if isinstance(plugins, list) else []),
                                     os.path.join(folder, "cli-plugins")]
    return config


def endpoint(source: Dict[str, Any], folder: str, environ: Mapping[str, str]) -> str:
    """The Docker host of your current context (DOCKER_CONTEXT, else the config's currentContext), read from the
    context's meta.json; "" for no context, the default one or one that does not read."""
    name = environ.get("DOCKER_CONTEXT") or source.get("currentContext") or ""
    if not name or name == DEFAULT_CONTEXT:
        return ""
    meta = files.read_json(os.path.join(folder, "contexts", "meta", hashlib.sha256(name.encode()).hexdigest(),
                                        "meta.json"))
    docker = (meta.get("Endpoints") or {}).get("docker") or {}
    host = docker.get("Host") if isinstance(docker, dict) else ""
    return host if isinstance(host, str) else ""


STAND_IN = """#!/bin/sh
# Stands in for docker-credential-{name}: Docker Desktop's helper makes macOS ask about tmux. Same items, from the keychain.
if command -v docker-credential-{keychain} >/dev/null 2>&1; then
    exec docker-credential-{keychain} "$@"
fi
case "$1" in
    get) echo "credentials not found in native keychain"; exit 1 ;;
    list) echo "{{}}" ;;
esac
exit 0
"""


OPEN_STAND_IN = """#!/bin/sh
# Stands in for open: the app it opens (Docker Desktop) must not keep a session's Docker folder. Same arguments.
if [ -n "${{{from_}}}" ]; then
    if [ "${{{from_}}}" = "$HOME/.docker" ]; then unset DOCKER_CONFIG; else DOCKER_CONFIG="${{{from_}}}"; export DOCKER_CONFIG; fi
    unset {from_}
fi
exec "${{{open_}:-/usr/bin/open}}" "$@"
"""


def app_data_helpers(sources: List[str]) -> List[str]:
    """The helper names in the config.json of each folder in `sources` (credsStore and credHelpers) that read Docker
    Desktop's app data."""
    names = set()
    for folder in sources:
        config = files.read_json(os.path.join(folder, "config.json"))
        helpers = config.get("credHelpers")
        used = [config.get("credsStore"), *(helpers.values() if isinstance(helpers, dict) else [])]
        names.update(name for name in used if name in APP_DATA_HELPERS)
    return sorted(names)


def stand_in_folder(state_dir: str, environ: Optional[Mapping[str, str]] = None, home: Optional[str] = None) -> str:
    """The folder under `state_dir` with an `open` that hands your Docker config to what it opens and a
    docker-credential-<name> for each Docker Desktop helper your config names, each passing its arguments, input and
    exit code to docker-credential-osxkeychain; "" when you have no Docker folder. Jib reads ~/.docker/config.json as
    well as DOCKER_CONFIG, so both are read."""
    environ = os.environ if environ is None else environ
    home = _home(home)
    if not os.path.isdir(source_dir(environ, home)):
        return ""
    names = app_data_helpers(list(dict.fromkeys([source_dir(environ, home), os.path.join(home, ".docker")])))
    folder = os.path.join(state_dir, BIN_FOLDER)
    os.makedirs(folder, exist_ok=True)
    _write_script(os.path.join(folder, "open"), OPEN_STAND_IN.format(from_=FROM, open_=OPEN_FROM))
    for name in names:
        _write_script(os.path.join(folder, f"docker-credential-{name}"), STAND_IN.format(name=name, keychain=KEYCHAIN))
    return folder


def _write_script(path: str, text: str) -> None:
    with open(path, "w") as out:
        out.write(text)
    os.chmod(path, 0o700)


def pairs(state_dir: str, environ: Optional[Mapping[str, str]] = None, home: Optional[str] = None) -> List[str]:
    """tmux new-session's -e pairs that give a session its own Docker config, written under `state_dir`; [] when you
    have no Docker folder. DOCKER_HOST (the current context's endpoint) is left out when you set it yourself; FROM
    names your folder."""
    environ = os.environ if environ is None else environ
    folder = source_dir(environ, _home(home))
    if not os.path.isdir(folder):
        return []
    source = files.read_json(os.path.join(folder, "config.json"))
    own = os.path.join(state_dir, FOLDER)
    files.write_json(os.path.join(own, "config.json"), config_for(source, folder))
    values = [f"DOCKER_CONFIG={own}"]
    host = endpoint(source, folder, environ)
    if host and "DOCKER_HOST" not in environ:
        values.append(f"DOCKER_HOST={host}")
    values.append(f"{FROM}={folder}")
    return [part for value in values for part in ("-e", value)]
