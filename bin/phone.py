#!/usr/bin/env python3
"""Open the dashboard from your phone: one Tailscale serve rule on this Mac (config "phone_access").

    phone.py off        removes pr-watch's rule, if it is still there (uninstall.sh)

On: `tailscale serve --bg --https=443 http://127.0.0.1:<port>` (http on port 80 when the tailnet has no HTTPS
certificates), so the phone opens https://<mac>.<tailnet>.ts.net/?t=<token>. A port that serves something else
already is never taken. Off: only that rule goes (`tailscale serve --https=443 off`), never `serve reset`. Never
Funnel; never the tailnet's settings, its access rules or another device. What pr-watch set is kept in
<state_dir>/phone.json ({"scheme", "port"}), so it knows its own rule from someone else's.

PR_WATCH_TAILSCALE: the tailscale command to run (the tests' fake one; a path that does not exist: not installed).
"""
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402

PLACES = ("/usr/local/bin/tailscale", "/opt/homebrew/bin/tailscale",
          "/Applications/Tailscale.app/Contents/MacOS/Tailscale")
RULE_FILE = "phone.json"
PORTS = {"https": 443, "http": 80}
DOWNLOAD = "https://tailscale.com/download"
DNS_PAGE = "https://login.tailscale.com/admin/dns"
PHONES = ("ios", "android")
TIMEOUT = float(os.environ.get("PR_WATCH_TAILSCALE_TIMEOUT") or 20)
LINK = re.compile(r"https://login\.tailscale\.com/\S+")


def cli():
    """The tailscale command, or None when it is not installed."""
    given = os.environ.get("PR_WATCH_TAILSCALE")
    if given is not None:
        return given if os.access(given, os.X_OK) else None
    found = shutil.which("tailscale")
    return found or next((place for place in PLACES if os.access(place, os.X_OK)), None)


def text_of(output):
    return output.decode(errors="replace") if isinstance(output, bytes) else output or ""


def run(*args, timeout=None):
    """(exit code, output, error) of one tailscale command; a missing CLI or a timeout is exit 127 / 124. A serve
    that waits for the tailnet's approval prints a login.tailscale.com link and waits: the timeout's message says
    to open it."""
    command = cli()
    if not command:
        return 127, "", "Tailscale is not installed"
    timeout = timeout or TIMEOUT
    try:
        done = subprocess.run([command, *args], capture_output=True, text=True, timeout=timeout,
                              stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired as late:
        link = LINK.search(text_of(late.stdout) + text_of(late.stderr))
        if link:
            return 124, "", (f"Serve is not allowed in your Tailscale network yet: open {link.group(0).rstrip('.')} "
                             "to allow it, then switch on again")
        return 124, "", f"tailscale {' '.join(args)} did not answer in {timeout:g} s"
    except OSError as failure:
        return 127, "", str(failure)
    return done.returncode, done.stdout, done.stderr


def last_line(text):
    lines = [line for line in (text or "").strip().splitlines() if line.strip()]
    return lines[-1].strip() if lines else ""


def facts():
    """What `tailscale status --json` says: {installed, running, name (this Mac's ts.net name), https (the tailnet
    gives it certificates), phone (a phone is in the tailnet), login (this Mac's Tailscale user)}."""
    found = {"installed": bool(cli()), "running": False, "name": "", "https": False, "phone": False, "login": ""}
    if not found["installed"]:
        return found
    out = run("status", "--json")[1]           # stopped: an error and no JSON, which reads as not running
    try:
        status = json.loads(out or "{}")
    except ValueError:
        status = {}
    if not isinstance(status, dict):
        status = {}
    self = status.get("Self") or {}
    users = status.get("User") or {}
    found.update(running=status.get("BackendState") == "Running",
                 name=str(self.get("DNSName") or "").rstrip(".").lower(),
                 https=bool(status.get("CertDomains")),
                 phone=any(str((peer or {}).get("OS") or "").lower() in PHONES
                           for peer in (status.get("Peer") or {}).values()),
                 login=str((users.get(str(self.get("UserID"))) or {}).get("LoginName") or ""))
    return found


def serve_config():
    """`tailscale serve status --json` as a dict ({} when nothing is served)."""
    code, out, err = run("serve", "status", "--json")
    if code:
        raise RuntimeError(last_line(err or out) or f"tailscale serve status failed (exit {code})")
    try:
        config = json.loads(out.strip() or "{}")
    except ValueError:
        raise RuntimeError("tailscale serve status gave no JSON")
    return config if isinstance(config, dict) else {}


def target(port):
    return f"http://127.0.0.1:{port}"


def recorded(state_dir):
    try:
        with open(os.path.join(state_dir, RULE_FILE)) as source:
            rule = json.load(source)
        return rule if isinstance(rule, dict) and rule.get("scheme") in PORTS else None
    except (OSError, ValueError):
        return None


def rule_on(serve, name, scheme):
    """What this Mac serves on the scheme's port: None (nothing), or the proxy target of "/" ("" when the port
    serves something that is no plain proxy at "/", e.g. other paths, a folder, or a TCP forward)."""
    port = PORTS[scheme]
    tcp = (serve.get("TCP") or {}).get(str(port))
    web = {key: value for key, value in (serve.get("Web") or {}).items() if key.endswith(f":{port}")}
    if not tcp and not web:
        return None
    handlers = {}
    for entry in web.values():
        handlers.update((entry or {}).get("Handlers") or {})
    if tcp and not (tcp.get("HTTPS") or tcp.get("HTTP")) or set(handlers) != {"/"}:
        return ""
    return str(handlers["/"].get("Proxy") or "")


def ours(proxy, rule, port):
    """A proxy target is pr-watch's: the one it recorded, or this server's."""
    return bool(proxy) and proxy in {target(port), target((rule or {}).get("port"))}


def state(config, port, state_dir, token):
    """What Settings shows: {on, installed, running, name, scheme, url, served (pr-watch's rule is up, at this
    port), lines [{text, link, level}]}: each missing piece one plain line with its fix."""
    found = facts()
    on = bool(config.get("phone_access"))
    scheme = "https" if found["https"] else "http"
    answer = {"on": on, "installed": found["installed"], "running": found["running"], "name": found["name"],
              "scheme": scheme, "url": "", "served": False, "lines": []}
    say = lambda text, link=None, level="warn": answer["lines"].append({"text": text, "link": link, "level": level})
    if not found["installed"]:
        say("Tailscale is not installed on this Mac: install it, then log in.", DOWNLOAD, "bad")
        return answer
    if not found["running"] or not found["name"]:
        say("Tailscale is stopped or not logged in on this Mac: open Tailscale and log in.", None, "bad")
        return answer
    if not found["phone"]:
        say("No phone in your Tailscale network yet: install Tailscale on your phone and log in with the same "
            "account.", DOWNLOAD)
    if not found["https"]:
        say("Works over http. For https, switch on HTTPS Certificates in the Tailscale admin console, DNS page.",
            DNS_PAGE, "info")
    try:
        serve = serve_config()
    except RuntimeError as failure:
        say(f"Tailscale serve did not answer: {failure}", None, "bad")
        return answer
    rule, proxy = recorded(state_dir), rule_on(serve, found["name"], scheme)
    if proxy is not None and not ours(proxy, rule, port):
        say(f"Port {PORTS[scheme]} of this Mac's Tailscale address serves something else already: pr-watch leaves "
            "it as it is. Free it (tailscale serve status) to use this.", None, "bad")
    if (serve.get("AllowFunnel") or {}).get(f"{found['name']}:{PORTS[scheme]}"):
        say(f"Funnel is on for port {PORTS[scheme]}: it opens that port to the internet. pr-watch refuses anyone "
            f"but your own Tailscale account, but turn Funnel off: tailscale funnel {PORTS[scheme]} off.", None, "bad")
    answer["served"] = proxy == target(port)
    if on:
        answer["url"] = f"{scheme}://{found['name']}/?t={token}"
        if not answer["served"] and not any(line["level"] == "bad" for line in answer["lines"]):
            say("Not served right now: switch it off and on again.", None, "bad")
    return answer


def serve_args(scheme, what):
    return ["serve", "--bg", f"--{scheme}={PORTS[scheme]}", what] if what != "off" else \
        ["serve", f"--{scheme}={PORTS[scheme]}", "off"]


def turn_on(port, state_dir):
    """Adds pr-watch's rule for this server's port (replacing its own older one). Returns (ok, message)."""
    found = facts()
    if not found["installed"]:
        return False, "Tailscale is not installed on this Mac"
    if not found["running"] or not found["name"]:
        return False, "Tailscale is stopped or not logged in on this Mac: open Tailscale and log in"
    scheme = "https" if found["https"] else "http"
    try:
        serve = serve_config()
    except RuntimeError as failure:
        return False, str(failure)
    rule, proxy = recorded(state_dir), rule_on(serve, found["name"], scheme)
    if proxy is not None and not ours(proxy, rule, port):
        return False, f"port {PORTS[scheme]} of this Mac's Tailscale address serves something else: left as it is"
    if rule and rule["scheme"] != scheme:                  # certificates came or went: the old rule goes first
        drop(rule, found["name"], port)
    if proxy == target(port):
        prwatch.write_json(os.path.join(state_dir, RULE_FILE), {"scheme": scheme, "port": port})
        return True, f"served at {scheme}://{found['name']}"
    if proxy:                                              # its own, at an older port: that one goes first
        code, out, err = run(*serve_args(scheme, "off"))
        if code:
            return False, last_line(err or out) or f"tailscale serve off failed (exit {code})"
    code, out, err = run(*serve_args(scheme, target(port)))
    if code:
        return False, last_line(err or out) or f"tailscale serve failed (exit {code})"
    prwatch.write_json(os.path.join(state_dir, RULE_FILE), {"scheme": scheme, "port": port})
    return True, f"served at {scheme}://{found['name']}"


def drop(rule, name, port):
    """Takes pr-watch's rule off, only while the port still serves what pr-watch put there."""
    try:
        proxy = rule_on(serve_config(), name, rule["scheme"])
    except RuntimeError as failure:
        return False, str(failure)
    if proxy is None:
        return True, "nothing served"
    if not ours(proxy, rule, port):
        return True, "that port serves something else now: left as it is"
    code, out, err = run(*serve_args(rule["scheme"], "off"))
    if code:
        return False, last_line(err or out) or f"tailscale serve off failed (exit {code})"
    return True, "rule removed"


def turn_off(port, state_dir):
    """Removes pr-watch's rule (if it is still there) and forgets it. Returns (ok, message)."""
    rule = recorded(state_dir)
    if not rule:
        return True, "nothing served"
    ok, message = drop(rule, facts()["name"], port) if cli() else (True, "Tailscale is not installed")
    if ok:
        try:
            os.remove(os.path.join(state_dir, RULE_FILE))
        except OSError:
            pass
    return ok, message


def release(port, state_dir):
    """When the server stops for good: its rule goes, so the port it names serves nobody else later (the next
    server adds it again, repoint). phone_access and phone.json stay."""
    rule = recorded(state_dir)
    if not rule or not cli():
        return None
    return drop(dict(rule, port=port), facts()["name"], port)


def repoint(config, port, state_dir):
    """At a server's start: with phone access on and pr-watch's rule at another port (or gone), serve this port.
    Returns (ok, message), or None when nothing needed doing."""
    if not config.get("phone_access") or not cli():
        return None
    found = facts()
    if not found["running"] or not found["name"]:
        return None
    try:
        proxy = rule_on(serve_config(), found["name"], "https" if found["https"] else "http")
    except RuntimeError:
        return None
    if proxy == target(port):
        return None
    return turn_on(port, state_dir)


class Access:
    """Who may open the dashboard through Tailscale: this Mac's ts.net name (Host) and its Tailscale user
    (Tailscale-User-Login), read from `tailscale status` at most every `every` seconds."""

    def __init__(self, every=300, retry=30):
        self.every, self.retry = every, retry
        self.name, self.login, self.at, self.lock = "", "", 0.0, threading.Lock()

    def known(self, host=None):
        with self.lock:
            now = time.time()
            stale = now - self.at > self.every or (host and host != self.name and now - self.at > self.retry)
            if stale:
                found = facts() if cli() else {"name": "", "login": ""}
                self.name, self.login, self.at = found["name"], found["login"], now
            return self.name, self.login


def main():
    if sys.argv[1:] != ["off"]:
        sys.exit(__doc__)
    config = prwatch.load()
    ok, message = turn_off(0, config["state_dir"])
    print(f"phone access: {message}")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
