#!/usr/bin/python3
"""A skill clash (bin/skillclash.py) settled with the session that made the edit, else with you: the watcher carries
each one step on at each start (follow()).

The Claude session that made the edit (bin/skills/skillauthor.py), when it runs and takes messages, gets a channel: a file in
<state_dir>/channels/ with a first message that stands on its own (both sides' lines and the question), sent to it by
the messenger (core/messenger.py). It answers in that file, its last line SETTLED, or ASK-MAINTAINER and why. The
clash is settled once it is gone. No such session, a message that fails, no answer in WAIT s, ASK-MAINTAINER, or
SETTLED with the clash still there: it waits for you, with one notification (in the working hours) and the Errors
line saying what waits and where. One channel per clash, never a second: a clash is asked before its message goes, so
a step that fails after the send never sends it again.
"""
import difflib
import functools
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from devsession.api import devsession  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
from skills.api import skillauthor  # noqa: E402
import skillclash  # noqa: E402
from core import files, messenger  # noqa: E402
from skillclash import ASKED, FOUND, SETTLED, WAITS, stamp, words  # noqa: E402
from skills.api import skillfiles as _skillfiles  # noqa: E402
copy_dir, link_path = _skillfiles.copy_dir, _skillfiles.link_path

WAIT = 30 * 60                                         # s for the session's answer
DIFF_LINES = 80                                        # of the two sides' lines in the message, at most
GROUP = "pr-watch-skill-clash"                         # the notification's
ANSWERS = ("ASK-MAINTAINER", "SETTLED")                # the last line of the session's answer
NEEDS_YOU = "Skill {skill}: an edit clashes with the update: needs you"
CHANNEL = ("# Chat log `{name}`: pr-watch ⇄ {who} · skill {skill}, {file}\n\n"
           "> **Rules.** Read the message below and do what it asks. Append your answer at the end of this file; never "
           "edit the message. Its last line: SETTLED, or ASK-MAINTAINER and why.\n\n---\n\n"
           "### [{at}] pr-watch → {who}: {title}\n\n{body}\n")
BODY = ("{what}\n\nWhere the update's copy and yours differ (\"-\" the update's lines, \"+\" yours):\n\n"
        "```diff\n{diff}\n```\n\n{ask} Change only the skill's file in {copy}. Write it neutral: no people's names, "
        "ticket keys or service names.\nThen append your answer at the end of {channel}. Its last line: SETTLED, or "
        "ASK-MAINTAINER and why.")


def follow(config, now=None, sessions=None, send=None):
    """Each clash not settled, one step on (sessions: health.sessions(), send: reviews.send, both for the tests).
    Never raises: a clash that fails is one actions.log line, the others go on, and the next start tries it again."""
    now = now or prwatch.clock()
    for key, clash in sorted(skillclash.read(config).items()):
        try:
            if clash.get("status") != SETTLED:
                keep = functools.partial(skillclash.change, config, key)   # the clash's fields, written
                fields = step(config, clash, now, sessions, send or reviews.send, keep)
                if fields:
                    keep(fields)
        except Exception as failure:
            prwatch.log_action(config["state_dir"], f"skill clash {key} not followed: {prwatch.one_line(failure)}")


def step(config, clash, now, sessions, send, keep):
    """The fields a clash changes now, or None: settled once gone; a new one asked of its session, or it waits for
    you; an asked one waits for you on its answer or after WAIT s; one that waits notifies once, in the hours.
    keep(fields) writes fields of the clash at once."""
    if skillclash.KINDS[clash["kind"]]["gone"](clash):
        prwatch.recovered(skillclash.SOURCE, words(clash, "line"), state_dir=config["state_dir"])
        prwatch.log_action(config["state_dir"], f"skill {clash['skill']}: the clash in {clash['file']} is settled")
        return {"status": SETTLED, "settledAt": stamp(now)}
    if clash["status"] == FOUND:
        return ask(config, clash, now, sessions, send, keep)
    if clash["status"] == ASKED:
        why = answer(clash, now)
        return wait(config, clash, why, now) if why else None
    return None if clash.get("notified") else notify(config, clash, now)


def live(edited, sessions):
    """The session that made the edit as the messenger takes it ({name, session, cwd}), when it runs and takes
    messages; else None."""
    found = health.sessions() if sessions is None else sessions
    one = next((one for one in devsession.yours(found) if one["session"] == edited["session"] and one.get("messaging")),
               None)
    return {"name": one["name"] or one["session"], "session": one["session"], "cwd": one["cwd"]} if one else None


def ask(config, clash, now, sessions, send, keep):
    skill = clash["skill"]
    try:
        since = os.path.getmtime(clash["path"])
    except OSError:
        since = 0.0
    edited = skillauthor.who(skill, (link_path(skill), copy_dir(config, skill)), clash["file"], since)
    if not edited:
        return wait(config, clash, "no Claude session's log has the edit", now)
    target = live(edited, sessions)
    if not target:
        return wait(config, clash, f"the session that made the edit ({edited['session']}) is closed or takes no "
                                   "messages", now)
    channel, text = open_channel(config, clash, target, now)
    asked = {"session": target["session"], "name": target["name"], "channel": channel, "sent": stamp(now),
             "from": os.path.getsize(channel)}                # an answer written while the message goes is after it
    keep(dict(asked, status=ASKED))                         # before it goes: no second message after a failure
    status, notice = send(config, target, text)
    if status in messenger.MISSED:
        return wait(config, clash, f"the message to {target['name']} failed: {notice}", now, **asked)
    prwatch.log_action(config["state_dir"], f"skill {skill}: the clash in {clash['file']} asked of {target['name']} "
                                            f"({status}{': ' + notice if notice else ''}); the talk: {channel}")
    return dict(asked, status=ASKED)


def two_sides(clash):
    """The lines where the update's copy and yours differ, as a diff, DIFF_LINES at most."""
    def lines(path):
        try:
            with open(path, encoding="utf-8", errors="replace") as source:
                return source.read().splitlines()
        except OSError:
            return []
    found = list(difflib.unified_diff(lines(clash["other"]), lines(clash["path"]), "the update's", "yours", n=2,
                                      lineterm=""))
    more = len(found) - DIFF_LINES
    return "\n".join(found[:DIFF_LINES] + ([f"… {more} more lines: compare the two files"] if more > 0 else []))


def open_channel(config, clash, target, now):
    """The channel's file, with pr-watch's first message, and that message: (path, text)."""
    channel = os.path.join(config["state_dir"], "channels", f"SKILL-{clash['id']}.md")
    title = words(clash, "title")
    body = BODY.format(what=words(clash, "what"), diff=two_sides(clash), ask=words(clash, "ask"),
                       copy=copy_dir(config, clash["skill"]), channel=channel)
    at = now.astimezone().strftime("%Y-%m-%d %H:%M")
    files.write_text(channel, CHANNEL.format(name=f"skill-{clash['id']}", who=target["name"], skill=clash["skill"],
                                             file=clash["file"], at=at, title=title, body=body))
    return channel, f"pr-watch: {title}\n\n{body}"


def reply(clash):
    """(ASK-MAINTAINER or SETTLED, why) of the session's answer in the channel, after pr-watch's message; None."""
    try:
        with open(clash["channel"], "rb") as source:
            source.seek(clash.get("from") or 0)
            return messenger.marked(source.read().decode("utf-8", "replace"), ANSWERS)
    except (OSError, TypeError):
        return None


def answer(clash, now):
    """Why an asked clash waits for you now, or None while its session may still answer."""
    said = reply(clash)
    if said and said[0] == "ASK-MAINTAINER":
        return f"{clash['name']} asks you: {said[1] or 'no reason given'}"
    if said:
        return f"{clash['name']} said SETTLED, but the clash is still there"
    if (now - prwatch.parse_stamp(clash["sent"])).total_seconds() >= WAIT:
        return f"no answer from {clash['name']} in {WAIT // 60} min"
    return None


def wait(config, clash, why, now, **more):
    """The fields of a clash that waits for you now: its Errors line says why and where, and one notification."""
    skillclash.say(config, clash, why, talk=more.get("channel") or clash.get("channel"))
    prwatch.log_action(config["state_dir"], f"skill {clash['skill']}: the clash in {clash['file']} waits for you: "
                                            f"{why}")
    return dict(more, status=WAITS, why=why, **notify(config, clash, now))


def notify(config, clash, now):
    """One notification, by the rule every part keeps (none outside the hours: then at a later start)."""
    sent = prwatch.notify_by_rule(config, NEEDS_YOU.format(skill=clash["skill"]), group=GROUP, at=now)
    return {"notified": stamp(now)} if sent else {}
