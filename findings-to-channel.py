#!/usr/bin/python3
"""findings-to-channel.py [--hours 4]: a stopgap until "Send to channel" ships (2026-10-03). Follows actions.log; after
each private review of a PR of yours whose channel is open, appends one message to that channel from the review side
with what the review found: new, fixed, and every finding still open, in the words of Copy as prompt (pr-watch's own
channel.findings_text). Findings marked Done or Not relevant are left out. Stops by itself after --hours.
The maintainer: "I'm tired of reopening and closing the channels for my dev sessions to see the new issues"."""
import json
import os
import re
import sys
import time
from datetime import datetime

APP_BIN = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
sys.path.insert(0, APP_BIN)
sys.dont_write_bytecode = True
import channel  # noqa: E402  (pr-watch's own: findings_text, ALIAS)

STATE = os.path.expanduser("~/Workspace/tickets/.pr-watch")
LOG = os.path.join(STATE, "actions.log")
LINE = re.compile(r"^\S+ (?P<repo>[a-z0-9_-]+) PR (?P<pr>\d+): private review at (?P<head>[0-9a-f]+): "
                  r"(?P<n>\d+) findings?(?: \((?P<new>\d+) new, (?P<fixed>\d+) fixed\))?")


def channel_of(repo, pr):
    try:
        records = json.load(open(os.path.join(STATE, "channels", "pr-channels.json")))
    except (OSError, ValueError):
        return None
    record = records.get(f"{repo}#{pr}")
    if not record or record.get("closing") or not os.path.exists(record.get("file") or ""):
        return None
    return record


def open_findings(repo, pr):
    try:
        review = json.load(open(os.path.join(STATE, "self-review", repo, f"{pr}.json")))
    except (OSError, ValueError):
        return []
    return [f for f in review.get("findings") or [] if isinstance(f, dict) and not f.get("mark")]


def post(match):
    repo, pr, head = match["repo"], int(match["pr"]), match["head"][:7]
    record = channel_of(repo, pr)
    if not record:
        return
    findings = open_findings(repo, pr)
    new, fixed = match["new"], match["fixed"]
    counts = f"{new} new, {fixed} fixed, " if new is not None else ""
    what = f"{counts}{len(findings)} open" if findings else f"{counts}nothing open"
    body = channel.findings_text(findings) if findings else "Nothing open: every finding is fixed or settled."
    now = datetime.now().strftime("%Y-%m-%d %H:%M")
    text = (f"\n### [{now}] {channel.ALIAS} → {repo}: the review at `{head}`: {what}\n\n{body}\n\n"
            f"Questions about a finding, or what was done about it, can go here.\n\n---\n")
    with open(record["file"], "a") as out:
        out.write(text)
    print(f"{now} posted to {record['name']}: {what}", flush=True)


def main():
    hours = float(sys.argv[sys.argv.index("--hours") + 1]) if "--hours" in sys.argv else 4.0
    end = time.time() + hours * 3600
    with open(LOG) as log:
        log.seek(0, os.SEEK_END)
        while time.time() < end:
            line = log.readline()
            if not line:
                time.sleep(5)
                continue
            match = LINE.match(line.strip())
            if match:
                post(match)
    print("stopped: time is up", flush=True)


main()
