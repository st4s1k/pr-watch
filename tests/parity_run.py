#!/usr/bin/python3
"""The parity run: one scenario (a fixture folder of tests/fixtures/), the old Python app and `prw` each in a sandbox of
the old test kit (tests/sandbox.py: the same fake gh, fake claude and fake tmux, the same clock), the same screens read
from each, and what differs printed as JSON. Used by rust/prw/tests/testsuite/parity_both.rs; by hand:

    tests/parity_run.py <fixture> <path of prw>

The old app is read as the old tests read it: the cards' read, then dashboard/server.py. `prw` is read as it runs: its
own `serve`, once its first check is done. The views below are the screens' data both apps serve at the same addresses.
Python on purpose: it drives the old app through the old kit, and goes when the old Python goes.
"""
import json
import os
import re
import signal
import subprocess
import sys
import time
import urllib.request
from datetime import datetime, timezone

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sandbox  # noqa: E402

AT = datetime(2026, 11, 2, 12, 0, 0, tzinfo=timezone.utc)   # what {{now-5m}} counts back from, for both apps
PR_FIELDS = ("title", "author", "draft", "lines", "turn", "reason")
SUMMARY_FIELDS = ("configured", "off", "paused", "manual", "yourTurn", "needsYou", "running")


def get(base, token, route):
    with urllib.request.urlopen(f"{base}/api/{route}?t={token}", timeout=30) as answer:
        return json.loads(answer.read().decode() or "null")


def view(base, token, box):
    """What the screens say, the same shape for both apps: every PR's row, the header's numbers, the sessions listed,
    the notices, and every call that changes GitHub."""
    status, summary, sessions = (get(base, token, route) for route in ("status", "summary", "sessions"))
    prs = {}
    for repo in status["repos"]:
        for list_name, rows in (("reviews", repo["prs"]), ("mine", status["myPrs"])):
            for row in rows:
                if list_name == "mine" and row["repo"] != repo["name"]:
                    continue
                fields = {name: row.get(name) for name in PR_FIELDS if name != "author" or list_name == "reviews"}
                fields["ci"] = (row.get("ci") or {}).get("state")      # as each app says it: the page reads one set of words
                prs[f"{repo['name']}#{row['number']} {list_name}"] = fields
    writes = sorted(f"{call['method']} {call['path']}" for call in box.mutations() if call["method"] != "AUTH")
    return {"prs": prs, "summary": {name: summary.get(name) for name in SUMMARY_FIELDS},
            "sessions": sorted(f"{row['kind']} {row.get('key') or row['id']}" for row in sessions["rows"]),
            "notices": [notice if isinstance(notice, str) else json.dumps(notice, sort_keys=True)
                        for notice in status["notices"]],
            "writes": writes}


def old_view(fixture):
    with sandbox.Sandbox(fixture, seed=False, at=AT) as box:
        box.read_cards()
        proc, base, token = box.start_server(cards=False)
        try:
            box.settled(base, token)
            return view(base, token, box)
        finally:
            box.stop(proc)


def end_sessions(env, prw):
    """The sessions `prw` started are hosts of their own: ended with their process groups, none outlives the run."""
    done = subprocess.run([prw, "sessions", "--json"], env=env, capture_output=True, text=True)
    try:
        listed = json.loads(done.stdout)["sessions"]
    except (ValueError, KeyError):
        return
    for session in listed:
        if session.get("pid"):
            try:
                os.killpg(int(session["pid"]), signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass


def rust_view(fixture, prw):
    with sandbox.Sandbox(fixture, seed=False, at=AT) as box:
        env = dict(box.env, PRW_STATE_DIR=box.state, PRW_UPDATE_TICK="off", CLAUDE_CONFIG_DIR=box.home + "/.claude")
        server = subprocess.Popen([prw, "serve"], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                                  start_new_session=True)
        try:
            line = server.stdout.readline().strip() if server.stdout else ""
            found = re.match(r"(http://127\.0\.0\.1:\d+)/\?t=(\S+)", line)
            if not found:
                raise RuntimeError("prw serve did not print its address")
            base, token = found.groups()
            until = time.time() + 60
            while time.time() < until and get(base, token, "status").get("loading", True):
                time.sleep(0.25)
            time.sleep(1.5)                           # the first check's passes have started what they start
            return view(base, token, box)
        finally:
            end_sessions(env, prw)
            os.killpg(server.pid, signal.SIGTERM)


def differences(old, rust, where=""):
    """Every place the two views differ, both ways: a value of one against the other, or a thing only one side has."""
    if isinstance(old, dict) and isinstance(rust, dict):
        found = []
        for key in sorted(set(old) | set(rust)):
            path = f"{where}.{key}" if where else key
            if key not in rust:
                found.append({"where": path, "old": old[key], "rust": "(absent)"})
            elif key not in old:
                found.append({"where": path, "old": "(absent)", "rust": rust[key]})
            else:
                found += differences(old[key], rust[key], path)
        return found
    if old == rust:
        return []
    return [{"where": where, "old": old, "rust": rust}]


def main(fixture, prw):
    old, rust = old_view(fixture), rust_view(fixture, os.path.abspath(prw))
    json.dump({"scenario": fixture, "old": old, "rust": rust, "differences": differences(old, rust)},
              sys.stdout, indent=1, sort_keys=True)
    print()


if __name__ == "__main__":
    main(*sys.argv[1:3])
