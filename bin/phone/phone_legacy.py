"""Once, after the update from a release that opened the dashboard to the phone through Tailscale: its serve rule
goes (only a rule that still proxies to this dashboard, never `serve reset`, never anything else in Tailscale), and
phone_access starts off, so the user turns Same Wi-Fi on knowingly.

PR_WATCH_TAILSCALE: the tailscale command to run (the tests' fake one; a path that does not exist: not installed).
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from typing import Any, Dict, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from phone import phone  # noqa: E402

PLACES = ("/usr/local/bin/tailscale", "/opt/homebrew/bin/tailscale",
          "/Applications/Tailscale.app/Contents/MacOS/Tailscale")
PORTS = {"https": 443, "http": 80}


def cli():
    given = os.environ.get("PR_WATCH_TAILSCALE")
    if given is not None:
        return given if os.access(given, os.X_OK) else None
    return shutil.which("tailscale") or next((place for place in PLACES if os.access(place, os.X_OK)), None)


def run(command, *args):
    try:
        done = subprocess.run([command, *args], capture_output=True, text=True, timeout=10, stdin=subprocess.DEVNULL)
        return done.returncode, done.stdout
    except (OSError, subprocess.SubprocessError):
        return 1, ""


def old_rule(state_dir):
    """What the Tailscale release recorded in phone.json ({"scheme", "port"}), or None."""
    try:
        with open(os.path.join(state_dir, phone.RECORD)) as source:
            rule = json.load(source)
        return rule if isinstance(rule, dict) and rule.get("scheme") in PORTS else None
    except (OSError, ValueError):
        return None


def remove_rule(rule, port):
    """Takes the old rule off while its port still proxies to this dashboard (the port it recorded, or this one).
    Returns what it did, in one line."""
    command = cli()
    if not command:
        return "Tailscale is not installed: nothing to remove"
    code, out = run(command, "serve", "status", "--json")
    try:
        serve = json.loads(out or "{}") if not code else None
    except ValueError:
        serve = None
    if not isinstance(serve, dict):
        return "Tailscale serve did not answer: its old rule, if any, is left"
    number = PORTS[rule["scheme"]]
    ours = {f"http://127.0.0.1:{value}" for value in (rule.get("port"), port) if value}
    proxies = [str((((entry or {}).get("Handlers") or {}).get("/") or {}).get("Proxy") or "")
               for key, entry in (serve.get("Web") or {}).items() if key.endswith(f":{number}")]
    if not any(proxy in ours for proxy in proxies):
        return "no old rule of pr-watch's left"
    code, _ = run(command, "serve", f"--{rule['scheme']}={number}", "off")
    return "the old Tailscale serve rule removed" if not code else "the old Tailscale serve rule could not be removed"


def clean_up(state_dir: str, port: int, raw: Dict[str, Any]) -> Tuple[Optional[str], bool]:
    """Returns (what it did or None, whether phone_access must go off). Runs its Tailscale part once: the old
    record goes after it."""
    rule, done = old_rule(state_dir), None
    if rule:
        done = remove_rule(rule, port)
        phone.forget(state_dir)
    return done, bool(raw.get("phone_access")) and not phone.recorded(state_dir)
