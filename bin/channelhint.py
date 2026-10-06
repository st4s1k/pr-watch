#!/usr/bin/python3
"""The line a Claude session in your repo hears when its PR's private review has a channel open (bin/channel.py):
pr-watch's one hook in ~/.claude/settings.json (bin/session-start.sh) runs this at a session's start and at each
prompt. Nothing to set: the session's folder gives the repo (its git origin, a watched repo, with "Show waiting PRs
when you start Claude" on) and its branch the PR (the head branch its private review read). Once per channel per
session (heard.json in the channels folder); a session on another branch, or in another folder, hears nothing; nor
one pr-watch told already through Claude Code's messaging (bin/devtell.py). Only for a PR whose own Auto-fix is on
(bin/autofix.py), with Enable Auto-fix on: off, nobody hears anything (pr-watch tells your sessions nothing by
itself).

    channelhint.py <session id> <folder>    prints the line, or nothing
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import autofix  # noqa: E402
import channel  # noqa: E402
import channelwords  # noqa: E402
import devsession  # noqa: E402
import devtell  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402

HEARD = "heard.json"                                   # in the channels folder: {channel name: {session id: when}}
WATCH = {True: "; no watch: pr-watch brings each new message",   # a channel pr-watch carries (bin/channelcarry.py)
         False: "; watch it: this Claude Code takes no session messages, so pr-watch cannot bring them"}


def channel_on_branch(config, repo, branch):
    """(the open channel, its PR's private review) of the PR of `repo` whose head branch is `branch`, or None."""
    for record in channel.records(config).values():
        if record.get("repo") != repo["name"] or record.get("closing") or record.get("closed"):
            continue
        review = selfreview.read(config, repo["name"], record["pr"]) or {}
        if review.get("branch") == branch:
            return record, review
    return None


def heard_key(record):
    """A channel as the heard list knows it: its name and when it opened (a closed channel's name is free again)."""
    return f"{record['name']} {record.get('openedAt')}"


def first_time(config, record, session, now):
    """True the first time this session asks about this channel; the heard list keeps only open channels."""
    path = os.path.join(channel.folder(config), HEARD)
    with channel.locked(config):
        heard = read(path)
        if session in heard.get(heard_key(record), {}):
            return False
        live = {heard_key(kept) for kept in channel.records(config).values() if not kept.get("closing")}
        heard = {key: value for key, value in heard.items() if key in live and isinstance(value, dict)}
        heard.setdefault(heard_key(record), {})[session] = channel.stamp(now)
        prwatch.write_json(path, heard)
    return True


def read(path):
    try:
        with open(path) as source:
            data = json.load(source)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def line(config, session, folder, now=None):
    """The line for this session in `folder`, or "" (nothing open on its branch, or heard already). No channel open:
    no git call (every prompt of every session asks)."""
    if not channelwords.auto_fix(config) or not any(not record.get("closing")
                                                    for record in channel.records(config).values()):
        return ""
    repo = prwatch.session_repo(config, folder)
    branch = devsession.branch_of(folder) if repo else ""
    found = channel_on_branch(config, repo, branch) if branch else None
    if not found:
        return ""
    record, review = found
    if not autofix.active(config, repo["name"], record["pr"]):
        return ""                                         # its Auto-fix off: nothing by itself
    count = len(channelwords.open_findings(review))
    if not count or devtell.told_it(config, repo["name"], record["pr"], session) \
            or not first_time(config, record, session, now or prwatch.clock()):
        return ""                                         # nothing left open: the channel's turn closes it
    channel.told(config, repo["name"], record["pr"], folder)   # where the review may read your fixes before a push
    messaging = presence.messaging(session)
    if record.get("carried") and messaging:               # pr-watch tells it each new message from now on
        devtell.heard(config, repo["name"], record["pr"], session, now or prwatch.clock())
    return (f"{repo['name']} #{record['pr']}: {count} open finding{'' if count == 1 else 's'} of the private review "
            f"in channel {record['name']}; join it with {channel.join_line(record['name'], repo['name'])} · "
            f"{channelwords.AUTO_FIX[True]}" + (WATCH[messaging] if record.get("carried") else "")
            + " (from pr-watch; the open-channel skill says what to do)")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    session = re.sub(r"[^A-Za-z0-9._-]", "_", sys.argv[1])[:128]
    try:                                                  # every prompt of every session runs it: silent on any failure
        said = line(prwatch.load(), session, sys.argv[2])
    except (Exception, SystemExit):                       # SystemExit: no config yet
        return
    if said:
        print(said)


if __name__ == "__main__":
    main()
