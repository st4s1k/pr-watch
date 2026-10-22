#!/usr/bin/python3
"""Channels are gone: PR Watch carries each finding's thread itself (bin/thread/, bin/threadcarry.py). Each sync of the
skills (an update, an Install: bin/skillsync.py) closes the channels an older version opened for your PRs, once:
a last message in each says why, so a session still reading it knows, its row leaves the registry, and its record
goes. The file stays, with that message. The open-channel skill, its registry and the channels other sessions opened
stay as they are (the skill stays installed until you delete it). The telling of your sessions moves from the
channels folder to the state folder (bin/devtell.py).
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import clock, files, log  # noqa: E402

RECORDS = ("pr-channels.json", "heard.json")           # in the channels folder: pr-watch's own, gone with them
TELL = "tell.json"                                     # the telling, moved to the state folder
LAST = ("\n### [{at}] pr-watch → all: close\n\nThe channel is closed: PR Watch no longer has channels. It carries each "
        "finding's thread itself: it tells the Claude session on the PR's branch each finding, that session answers "
        "with `pr-watch-ctl.sh reply <repo> <pr> <id> \"<text>\"`, and the PR's My PRs card shows the thread under "
        "each finding. Nothing to ack: write nothing more here.\n")


def folder(config):
    return os.path.join(config["state_dir"], "channels")


def read(path):
    try:
        with open(path) as source:
            data = json.load(source)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def drop_row(registry, name):
    """The channel's row out of the skill's registry (a markdown table: `| name | file |`)."""
    try:
        with open(registry) as source:
            lines = source.readlines()
    except OSError:
        return
    kept = [line for line in lines if not line.startswith(f"| {name} |")]
    if kept != lines:
        files.write_text(registry, "".join(kept))


def close(config, now=None):
    """Closes each channel an older pr-watch opened, once. Returns the steps (none when there was nothing)."""
    where, now = folder(config), now or clock.clock()
    if os.path.isfile(os.path.join(where, TELL)) and not os.path.exists(os.path.join(config["state_dir"], TELL)):
        os.replace(os.path.join(where, TELL), os.path.join(config["state_dir"], TELL))
    steps = []
    for record in read(os.path.join(where, RECORDS[0])).values():
        if not isinstance(record, dict) or not record.get("name") or record.get("closed"):
            continue                                      # a closed one's note: nothing to say
        try:
            with open(record.get("file") or "", "a") as out:
                out.write(LAST.format(at=now.astimezone().strftime("%Y-%m-%d %H:%M")))
        except OSError:
            pass                                          # its file is gone already
        drop_row(os.path.join(where, "REGISTRY.md"), record["name"])
        steps.append(f"channel {record['name']} closed: PR Watch carries each finding's thread itself")
        log.log_action(config["state_dir"], f"{record.get('repo')} PR {record.get('pr')}: channel {record['name']} "
                                                "closed: PR Watch no longer has channels")
    for name in RECORDS:
        try:
            os.remove(os.path.join(where, name))
        except OSError:
            pass
    return steps
