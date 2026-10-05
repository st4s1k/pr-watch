#!/usr/bin/python3
"""Who is on each side of a channel (bin/channel.py), from Claude Code's own session list (bin/presence.py): busy,
idle or gone. The review's side is its session by id, once it joined; on a channel from before pr-watch carried them
(bin/channelcarry.py), it listens only while its watch of the channel's file runs. The repo's side is every session
open in the repo's folder that pr-watch did not start (the list cannot tell which of them joined). The timer's look
(observe(), in the channels' turn) keeps when each side was last seen, so a side that goes is "gone since" then.
"""
import os
import sys
import traceback
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import channel  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402

SOURCE = "channels"                                    # in the Errors panel
SEEN_EVERY = 60                                        # s between two writes of "still there" for a side that runs


def listing(config):
    """Claude Code's session list (bin/presence.py) while a channel is open, else None: no ps call for nothing."""
    return presence.sessions() if any(not record.get("closed") for record in channel.records(config).values()) else None


def watches(found):
    """The channel files a watch looks at now (presence.watched()), read once for all cards while a channel is open
    (found: listing()), else None."""
    return presence.watched() if found is not None else None


def of(config, repo_name, number, found, watched=None):
    """The sides of a PR's open channel as its card shows them (sides(); found: listing(), watched: watches()), or
    None."""
    record = channel.opened(config, repo_name, number)
    return sides(config, record, found, watched) if record else None


def side_sessions(config, record, found):
    """{alias: [its sessions that run now]}: the review's by its Claude Code session id (once it joined), the repo's
    every session open in the repo's folder that pr-watch did not start (the list cannot tell which of them joined).
    A side that cannot be told (no session id yet, no folder known for the repo) is left out."""
    there = {}
    if record.get("session"):
        there[channel.ALIAS] = [one for one in found if one["session"] == record["session"]]
    where = dict(prwatch.repo_folders(config)).get(record["repo"])
    if where:
        there[record["repo"]] = [one for one in found if not one["pr_watch"]
                                 and one["session"] != record.get("session")
                                 and presence.inside(one["cwd"], where)]
    return there


def watching(record, files=None):
    """True while a watch of the channel's file runs (channel.py watch, as only the review's join runs it), False when
    none does, None when ps cannot tell (files: watches(), else read here)."""
    files = presence.watched() if files is None else files
    return None if files is None else os.path.realpath(record["file"]) in files


def sides(config, record, found, watched=None):
    """Each side as the card shows it: [{alias, state, since, sessions}], state "busy" (one of its sessions works),
    "idle", "gone" (seen before, no session now; since: when it was last seen) or "none" (none seen since the channel
    opened); sessions: [{name, busy}]. The review's side idle also says whether its watch runs (watching: True, False,
    or None when ps cannot tell): idle and not watching, a message waits for nobody. None while closing, or with no
    session list on this Mac."""
    if found is None or record.get("closing"):
        return None
    seen, shown = record.get("seen") or {}, []
    for alias, running in side_sessions(config, record, found).items():
        state = ("busy" if any(one["busy"] for one in running) else "idle") if running \
            else "gone" if alias in seen or alias == channel.ALIAS else "none"   # the review ran when it joined
        side = {"alias": alias, "state": state, "since": seen.get(alias) if state == "gone" else None,
                "sessions": [{"name": one["name"], "busy": one["busy"]} for one in running]}
        if alias == channel.ALIAS and state == "idle" and not record.get("carried"):   # pr-watch carries: no watch
            side["watching"] = watching(record, watched)
        shown.append(side)
    return shown


def observe(config, now):
    """The timer's look at each open channel's sides: a side with a session that runs is "seen" now (written at
    most every SEEN_EVERY s), so a side that goes is "gone since" its last look. A failure here is one warning: it
    never stops the channels' turn."""
    try:
        found = listing(config)
        if not found:                                  # no channel, or no session running
            return
        with channel.locked(config):
            data, changed = channel.records(config), False
            for record in data.values():
                if record.get("closing"):
                    continue
                for alias, running in side_sessions(config, record, found).items():
                    last = (record.get("seen") or {}).get(alias)
                    if running and (not last or now >= prwatch.parse_stamp(last) + timedelta(seconds=SEEN_EVERY)):
                        record.setdefault("seen", {})[alias] = channel.stamp(now)
                        changed = True
            if changed:
                channel.save(config, data)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"A channel's sides could not be read: {prwatch.one_line(failure, 200)}",
                       detail=traceback.format_exc(), state_dir=config["state_dir"])
