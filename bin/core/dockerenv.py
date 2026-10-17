"""The Docker config of a session PR Watch starts in tmux. With `"credsStore": "desktop"` in ~/.docker/config.json,
every pull runs docker-credential-desktop, which reaches into Docker Desktop's app data, and macOS asks "tmux would
like to access data from other apps" (Allow does not stick: it asks again at each pull). A session gets its own
DOCKER_CONFIG, <state_dir>/docker, made from yours: no credsStore and no current context (DOCKER_HOST names the
context's endpoint instead). Saved logins (an `auths` entry or a `credHelpers`) are read from the keychain, where
Docker Desktop's helper writes them: `osxkeychain`. No Docker folder: nothing changes."""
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
DEFAULT_CONTEXT = "default"                            # the local socket: Docker's own default, no DOCKER_HOST needed


def source_dir(environ: Mapping[str, str], home: str) -> str:
    """Your Docker config folder: DOCKER_CONFIG when you set it, else ~/.docker."""
    return environ.get("DOCKER_CONFIG") or os.path.join(home, ".docker")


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


def pairs(state_dir: str, environ: Optional[Mapping[str, str]] = None, home: Optional[str] = None) -> List[str]:
    """tmux new-session's -e pairs that give a session its own Docker config, written under `state_dir`; [] when you
    have no Docker folder. DOCKER_HOST (the current context's endpoint) is left out when you set it yourself."""
    environ = os.environ if environ is None else environ
    folder = source_dir(environ, home if home is not None else os.path.expanduser("~"))
    if not os.path.isdir(folder):
        return []
    source = files.read_json(os.path.join(folder, "config.json"))
    own = os.path.join(state_dir, FOLDER)
    files.write_json(os.path.join(own, "config.json"), config_for(source, folder))
    values = [f"DOCKER_CONFIG={own}"]
    host = endpoint(source, folder, environ)
    if host and "DOCKER_HOST" not in environ:
        values.append(f"DOCKER_HOST={host}")
    return [part for value in values for part in ("-e", value)]
