#!/usr/bin/python3
"""Reading a channel file (bin/channel.py): its messages, its participants, who acked a close, and the watch.

A message's header is `### [<YYYY-MM-DD HH:MM>] <from> → <to>: <what>`, its time the Mac's local time; the
participants are the `> - **<alias>**:` lines of the file's header (skills/open-channel)."""
import os
import re
import sys
import time
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402

CLOSER = "pr-watch"                                    # who writes pr-watch's own lines (the close, a leave, no answer)
HEADER = re.compile(r"^### \[(\d{4}-\d\d-\d\d \d\d:\d\d)\] (.+)$")
SENT = re.compile(r"^(\S+) → (\S+?): ?(.*)$")             # a header after its time: from, to, what
MEMBER = re.compile(r"^> - \*\*([^*]+)\*\*:")            # a participant's line in the file's header


def messages(path):
    """[(from, to, what, body)] of every message in the file, oldest first."""
    try:
        with open(path) as source:
            lines = source.read().split("\n")
    except OSError:
        return []
    found = []
    for line in lines:
        head = HEADER.match(line)
        match = head and SENT.match(head.group(2))
        if match:
            found.append([*match.groups(), []])
        elif head is None and found:
            found[-1][3].append(line)
    return [(who, to, what, "\n".join(body).strip()) for who, to, what, body in found]


def sent(path):
    """[(from, to, what)] of every message in the file, oldest first."""
    return [(who, to, what) for who, to, what, _ in messages(path)]


def participants(path):
    """The aliases in the file's participants header."""
    try:
        with open(path) as source:
            return [match.group(1).strip() for match in map(MEMBER.match, source) if match]
    except OSError:
        return []


def word(what):
    """A message's first word, as the skill's lines say it: "ack", "leave", "close" ("ack, stopping my watch")."""
    return (what.strip().split() or [""])[0].strip(",.:;").lower()


def unacked(path):
    """The participants with no ack after pr-watch's newest close ([] once all did); a side whose last word was its
    leave is not waited for."""
    messages = sent(path)
    last = max((index for index, (who, _, what) in enumerate(messages) if who == CLOSER and word(what) == "close"),
               default=-1)
    acked = {who for who, _, what in messages[last + 1:] if word(what) == "ack"}
    final = {who: word(what) for who, _, what in messages[:last + 1]}   # each side's last word before the close
    return [alias for alias in participants(path) if alias not in acked and final.get(alias) != "leave"]


def last_message(path):
    """{text, at} of the newest message (its header after the time; at: a UTC stamp), or None."""
    try:
        with open(path) as source:
            found = [HEADER.match(line.rstrip("\n")) for line in source]
    except OSError:
        return None
    found = [match for match in found if match]
    if not found:
        return None
    moment, text = found[-1].groups()
    try:
        at = datetime.strptime(moment, "%Y-%m-%d %H:%M").astimezone().astimezone(timezone.utc).strftime(prwatch.STAMP)
    except ValueError:
        at = None
    return {"text": text, "at": at}


def watch(path, every=5):
    """The skill's watch as one command: a line per change, the newest message's header; ends when the file is
    gone."""
    try:
        last = os.path.getmtime(path)
    except OSError:
        print("closed: channel file deleted", flush=True)
        return
    while True:
        time.sleep(every)
        try:
            now = os.path.getmtime(path)
        except OSError:
            print("closed: channel file deleted", flush=True)
            return
        if now == last:
            continue
        last = now
        try:
            with open(path) as source:
                heads = [line.rstrip("\n") for line in source if line.startswith("### [") or re.match(r"## \d{4}-", line)]
        except OSError:
            heads = []
        print(f"changed: {heads[-1] if heads else ''}", flush=True)
