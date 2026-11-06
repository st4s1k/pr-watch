#!/usr/bin/python3
"""The parity run: one scenario (a fixture folder of tests/fixtures/, or a name of parity-scenarios.json: a fixture and
the switches it runs with), the old Python app and `prw` each in a sandbox of
the old test kit (tests/sandbox.py: the same fake gh, fake claude and fake tmux, the same clock), the same screens read
from each, and what differs printed as JSON. Used by rust/prw/tests/testsuite/parity_both.rs; by hand:

    tests/parity_run.py <scenario> <path of prw>

The old app is read as the old tests read it: the watcher's check once, the cards' read, then dashboard/server.py. `prw` is read as it runs: its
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

FIXTURES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures")
CYCLE = ["/usr/bin/python3", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin", "pr-watchd.py")]
AT = datetime(2026, 11, 2, 12, 0, 0, tzinfo=timezone.utc)   # what {{now-5m}} counts back from, for both apps
PR_FIELDS = ("title", "author", "draft", "lines", "turn", "reason")
SESSION_FIELDS = ("kind", "job", "repo", "pr", "state", "model", "effort")
SUMMARY_FIELDS = ("configured", "off", "paused", "manual", "yourTurn", "needsYou", "running")


def scenario(name):
    """(fixture folder, config patch) of a scenario: a name of tests/fixtures/parity-scenarios.json (a fixture and the
    switches it runs with), else a fixture folder by itself."""
    with open(os.path.join(FIXTURES, "parity-scenarios.json")) as known:
        found = json.load(known).get(name)
    return (found["fixture"], found.get("config", {})) if found else (name, {})


def merged(into, patch):
    for key, value in patch.items():
        if isinstance(value, dict) and isinstance(into.get(key), dict):
            merged(into[key], value)
        else:
            into[key] = value


def prepare(box, patch):
    """The scenario's switches, in the one config both apps read. Background sessions need a pr-review skill (a stub:
    the fake claude does the pass), as the old tests' background_on() has it."""
    box.edit_config(lambda config: merged(config, patch))
    if patch.get("auto_review", {}).get("background"):
        skill = os.path.join(box.home, ".claude", "skills", "pr-review")
        os.makedirs(skill, exist_ok=True)
        with open(os.path.join(skill, "SKILL.md"), "w") as out:
            out.write("---\nname: pr-review\n---\nA stub for the tests.\n")


def get(base, token, route):
    with urllib.request.urlopen(f"{base}/api/{route}?t={token}", timeout=30) as answer:
        return json.loads(answer.read().decode() or "null")


def mine_fields(row):
    """What the My PRs card of a PR says beyond its row: the merge line, what is still missing, Auto-fix."""
    ready = row.get("ready") or {}
    return {"merge": f"{(row.get('merge') or {}).get('kind')}: {(row.get('merge') or {}).get('text')}",
            "missing": [f"{one.get('kind')}: {one.get('say')} · {one.get('owner')}" for one in (ready.get("line") or {}).get("items", [])],
            "autoFix": (row.get("autoFix") or {}).get("on")}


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
                fields["queued"] = (row.get("queued") or {}).get("why")
                if list_name == "mine":
                    fields.update(mine_fields(row))
                prs[f"{repo['name']}#{row['number']} {list_name}"] = fields
    writes = sorted(f"{call['method']} {call['path']}" for call in box.mutations() if call["method"] != "AUTH")
    return {"prs": prs, "summary": {name: summary.get(name) for name in SUMMARY_FIELDS},
            "sessions": {row.get("tmux") or row.get("key") or row.get("id"): {name: row.get(name) for name in SESSION_FIELDS}
                         for row in sessions["rows"]},
            "notices": [notice if isinstance(notice, str) else json.dumps(notice, sort_keys=True)
                        for notice in status["notices"]],
            "writes": writes,
            "unanswered": sorted({" ".join(call.get("args") or [str(call.get("path"))])[:100] for call in box.unhandled()})}


def old_view(fixture, patch):
    with sandbox.Sandbox(fixture, seed=False, at=AT) as box:
        prepare(box, patch)
        box.run(CYCLE, env={"PR_WATCH_BEAT": "3600"})         # the watcher's check: what it posts, merges and starts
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


def rust_view(fixture, patch, prw):
    with sandbox.Sandbox(fixture, seed=False, at=AT) as box:
        prepare(box, patch)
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


def main(name, prw):
    fixture, patch = scenario(name)
    old, rust = old_view(fixture, patch), rust_view(fixture, patch, os.path.abspath(prw))
    json.dump({"scenario": name, "old": old, "rust": rust, "differences": differences(old, rust)},
              sys.stdout, indent=1, sort_keys=True)
    print()


if __name__ == "__main__":
    main(*sys.argv[1:3])
