#!/usr/bin/python3
"""A session PR Watch started (Auto-fix's fix session, the one on a ticket) that runs an older Claude Code than the
installed one goes on in a new window on the installed one, its conversation kept (`--resume <its session id>`, the
same folder, name and limits). Its ticket's record waits for the new process (ticketsession.restarting()), so the
session is neither called ended nor rogue, and what comes meanwhile is told once it is listed again. After each check of the watcher (register()): only while Claude Code's list shows it
idle and waiting on no prompt, never mid-turn; once per version (its start's "restarted"). Its first message after the
restart says so. The installed version is the one `claude` on PATH points at (a folder named by its version).

Why: the maintainer, 2026-10-19, on a fix session started on Claude Code 2.1.301 that refused every message while
sessions on 2.1.303 took theirs.
"""
import os
import re
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devhands  # noqa: E402
import devstart  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402
import ticketstart  # noqa: E402
from core import clock, tools  # noqa: E402
from health import api as health  # noqa: E402
from reviews import api as reviews  # noqa: E402
from thread import api as thread  # noqa: E402
from tickets import api as tickets  # noqa: E402

SOURCE = "claudeupdate"                                # its failures' source in the Errors panel
FAILED = "A session's restart on the installed Claude Code broke"
TEXT = ("pr-watch restarted this session on Claude Code {version}; your conversation is kept. Go on with what was "
        "open; if nothing was, say nothing.")


def installed():
    """The installed Claude Code's version: the name of the folder `claude` points at; None when it is not one."""
    claude = tools.find("claude")
    name = os.path.basename(os.path.realpath(claude)) if claude else ""
    return name if re.fullmatch(r"\d+(\.\d+)+", name) else None


def due(record, listed, version):
    """True when the session of `record` is listed idle, waiting on nothing, on a version other than `version`, and
    was not restarted on it already."""
    row = next((one for one in listed if record.get("session") and one.get("session") == record["session"]), None)
    return bool(row and row.get("version") and row["version"] != version and not row.get("busy")
                and not row.get("waiting") and record.get("restarted") != version)


def restart_fix(config, kept, hands, version):
    """Auto-fix's session `kept` (devstart's record) goes on in its window on the installed version."""
    repo_name, number = thread.pr_of(kept["pr"])
    branch = devhands.branch_of(selfreview.read(config, repo_name, number) or {})
    limits = devhands.pr_limits(config, kept["where"], branch, kept["session"])
    hands.launch(config, devhands.watched(config, repo_name), kept["tmux"], kept["where"], kept["session"],
                 kept.get("name"), TEXT.format(version=version), limits,
                 rules=devhands.pr_rules(config, kept["where"], limits), resume=True)


def fix_turn(config, listed, version, hands, now):
    """The fix sessions due, restarted: the tickets' keys."""
    done = []
    for ticket, kept in devstart.read(config).items():
        if health.live(kept) is False or not due(kept, listed, version):
            continue
        ticketsession.restarting(config, kept["session"], now)   # before its window goes: not ended, not rogue
        restart_fix(config, kept, hands, version)
        devstart.change(config, ticket, {**kept, "restarted": version})
        prwatch.log_action(config["state_dir"], f"{kept['pr']}: PR Watch's fix session restarted on Claude Code "
                                                f"{version}")
        done.append(ticket)
    return done


def restart_ticket(config, story, record, hands, version):
    """The session on a ticket (a start of My tickets) goes on in its window on the installed version, on the flags
    of Settings' "Building a ticket" row, as Acts.switch() does."""
    flags, _ = reviews.model_chosen(config, reviews.BUILDING)
    limits = ticketstart.limits_of(config, story, record, hands, record["where"], record["session"])
    hands.launch(config, devhands.watched(config, record.get("repo")), record["tmux"], record["where"],
                 record["session"], record.get("name"), TEXT.format(version=version), limits, flags,
                 system=ticketstart.system_of(config, record), resume=True,
                 status=ticketstart.status_of(config, record["key"]))


def ticket_turn(config, listed, version, hands, now):
    """The sessions on tickets due, restarted: the stories."""
    done = []
    for story, record in tickets.started(config["state_dir"]).items():
        if not due(record, listed, version):
            continue
        ticketsession.restarting(config, record["session"], now)
        restart_ticket(config, story, record, hands, version)
        if not tickets.settle_start(config["state_dir"], story, record, {**record, "restarted": version}):
            continue
        prwatch.log_action(config["state_dir"], f"{record['key']}: PR Watch's session on it restarted on Claude Code "
                                                f"{version}")
        done.append(story)
    return done


def turn(config, now, listed, version, hands=None):
    """Each session due, restarted; the keys of the ones that were. Nothing with no list or no installed version."""
    if not listed or not version:
        return []
    hands = hands or ticketstart.Hands()
    return fix_turn(config, listed, version, hands, now) + ticket_turn(config, listed, version, hands, now)


def after_check(config, now):
    """turn(), never raising: a failure goes to the Errors panel, and the next check tries again."""
    try:
        turn(config, now, health.sessions(), installed())
    except Exception as failure:                          # a window that would not start: the next check tries again
        prwatch.report(SOURCE, "warning", f"{FAILED}: {prwatch.one_line(failure, 200)}",
                       detail=traceback.format_exc(), state_dir=config["state_dir"], recovers=True)
        return
    prwatch.recovered(SOURCE, FAILED, state_dir=config["state_dir"], prefix=True)


def register(host):
    """The turn after each check of the watcher (the host gives its time as a text stamp)."""
    host.on("check", lambda config, state_dir, at: after_check(dict(config, state_dir=state_dir),
                                                               clock.parse_stamp(at)))
