"""The sessions' turn, at each check's start step (startstep.tick()) and each minute of the review timer: a finished
pass stays open for questions, then closes (sessionend.py); a pass over its time limit is stopped and gets one more
try; a session that ended before its pass did is cleaned up and said, with the last lines of its screen; a pass with no
claim ASK_MINUTES after its start and no work on its screen may be waiting for an answer; one on Opus idle with
its steps open is told to go on (keepgoing.py); one whose window froze is stopped (frozen.py); one whose first message a hook blocked is
stopped (blocked.py). A paused pass and one Claude's plan limit stopped have their own turn (the top's pause_turn() and
plan_turn()). What it ends badly goes to the Errors panel, marked recovered when a pass of that repo finishes."""
from __future__ import annotations

import os
import sys
import traceback
from datetime import datetime
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import paneinput, tmux  # noqa: E402
from core.github import pr_url  # noqa: E402
from core.log import one_line  # noqa: E402
from reviews import (blocked, folders, frozen, history, keepgoing, memory, passend, queue, ready, readsnow, records, rogue,  # noqa: E402
                     sessionend)
from reviews.ready import stamp  # noqa: E402
from reviews.top import Said, Top  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

ASK_MINUTES = 3                                        # no claim this long after the start: it may wait for an answer
DIED = "{tag}: {what} failed: the session ended before its pass did"         # what: queue.noun(), "private review" too
OVER = "{tag}: {what} stopped: over its {limit} min limit"
OVER_HINT = "{off} {then} If reviews need longer: ⚙ Settings → Time limit per pass."
CAME_OFF = "Its claim and lock came off."                   # a private review has neither: it posts nothing
POSTED_NOTHING = "Nothing was posted on GitHub."
SCREEN_LINES = 40                                          # what a session that died keeps of its screen
WORKING = "esc to interrupt"                              # on Claude Code's spinner line while it works
TURN_FAILED = "A turn failed for background session"


def settle(top: Top, config: Dict[str, Any], sessions: Dict[str, Any], now: datetime) -> List[Said]:
    """Each session's turn: a finished pass stays open for questions, then closes; a pass over its time limit is
    stopped; a session that ended before its pass did is cleaned up; a pass with no claim ASK_MINUTES after its start
    may be waiting for an answer. A record that cannot be read (written by hand) is dropped. A session whose turn
    fails otherwise (a tmux call that hangs) is reported and kept as it is for the next turn, the others' turns
    done. Changes `sessions`; returns what to log."""
    said: List[Said] = []
    waiting = sessionend.waiting_short(config)            # the short passes in line: read once for every window
    for name in sorted(sessions):
        try:
            said += settle_one(top, config, sessions, name, now, waiting)
        except (KeyError, TypeError, ValueError, AttributeError) as failure:
            if isinstance(sessions[name], dict):
                folders.drop_copy(config, sessions[name])
            del sessions[name]
            said.append((f"background session {name}: record dropped, it cannot be read "
                         f"({one_line(failure, 80)})", None))
        except Exception as failure:
            top.report(top.SOURCE, "warning", f"{TURN_FAILED} {name}; it is tried again at the next turn",
                       detail=f"{one_line(failure, 200)}\n{traceback.format_exc()}",
                       fix_hint="Nothing to do when it passes; when it stays, send the support bundle.",
                       state_dir=config["state_dir"])
    memory.sample(sessions, rogue.windows)                # each running pass's peak memory, for its end line
    return said


def settle_one(top: Top, config: Dict[str, Any], sessions: Dict[str, Any], name: str, now: datetime,
               waiting: Optional[Dict[str, List[Dict[str, Any]]]] = None) -> List[Said]:
    """settle() for one session (waiting: sessionend.waiting_short()): what to log."""
    record = sessions[name]
    tag, short = f"{record['repo']} PR {record['pr']}", f"{record['repo']} #{record['pr']}"
    what, private = queue.noun(record), bool(record.get("private"))
    server = tmux.server_of(name)
    how = (tmux.ended(name, server) or None) if server else None   # its command ended; its window kept its screen
    up = server is not None and how is None
    if record.get("passEndedAt"):
        said: List[Said] = []
        why = sessionend.close_why(top, config, record, name, server, up, now, waiting)   # "": it stays open
        if not record.get("told"):
            said.append((sessionend.finished(tag, queue.noun(record), name, record, why), None))
            record["told"] = True
            refused(top, config, record)
            for message in (DIED, OVER):                  # the passes of this repo work again
                for kind in ("background review", "private review", *shortpasses.nouns()):
                    ready.mended(top, config, message.format(tag=tag, what=kind, limit=record["limit"]), record["repo"])
        if why:
            if server:                                    # also a window whose Claude Code has ended
                tmux.kill(name)
            refused(top, config, record)                  # also what it was asked while open for questions
            history.ended(config, record, top.job_finished(config, record), now, why)
            said += sessionend.ended(top, config, name, record, why, now, tag, queue.noun(record),
                                     recheck_ended(top, config, record))
            folders.drop_copy(config, record)
            del sessions[name]
        return said
    if not up:
        screen = last_screen(config, name, server, how)
        if server:
            tmux.kill(name)
        running = readsnow.of_pass(top, config, record)   # before its claim goes
        note = passend.end_pass(top, config, record, "ended")
        refused(top, config, record)
        folders.drop_copy(config, record)
        del sessions[name]
        history.ended(config, record, history.died(how, server), now)
        died = DIED.format(tag=tag, what=what)
        failed(top, config, record, "error", died, f"tmux {name}{note}\n{screen}",
               f"{POSTED_NOTHING} {shortpasses.module(record).AGAIN} Why it ended: in the details."
               if shortpasses.kind(record) else
               f"{POSTED_NOTHING} Review now on its My PRs card starts it again. Why it ended: in the details."
               if private else
               f"{CAME_OFF} Its next event or Review now on its card starts a new pass. Why it ended: in the "
               "details; or run claude in the repo's folder: Claude Code may be logged out, or stop at a question.")
        return [(f"{died} (tmux {name}){note}", None)] \
            + queue.drop_hidden(top, config, running, record.get("repo"), record.get("pr"))   # an error: report() said it
    turned = top.plan_turn(config, sessions, name, record, now) or top.pause_turn(config, name, record, now)   # paused: no limit
    if turned is not None:
        return turned
    if now >= top.pause_ends(record, config):             # its time paused, or asleep, does not count
        note, running = top.stop_over(config, sessions, name, record, now, "stopped", "time limit",
                                      f"over its {record['limit']} min limit")
        repo = passend.repo_of(config, record)
        again = repo is not None and not record.get("retried")   # once: a second stop there only notifies
        if not again:
            then, more = ("It stopped there twice: Review now on its My PRs card starts a new pass." if private else
                          "It stopped there twice: Review now on its card, or its next event, starts a new pass."), \
                " again, not tried again"
        elif top.interval_of(config):
            then, more = "It is tried once more by itself.", "; it gets one more try"
        else:                                             # Manual: only Check now starts what waits
            then, more = "It is tried once more at the next Check now.", "; one more try at the next Check now"
        if again and repo is not None:
            top.try_again(config, repo, record, retried=True)
        over = OVER.format(tag=tag, what=what, limit=record["limit"])
        failed(top, config, record, "warning", over, f"tmux {name}{note}",
               OVER_HINT.format(off=POSTED_NOTHING if private or shortpasses.kind(record) else CAME_OFF, then=then))
        return [(f"{over} (tmux {name}){note}"
                 + ("; queued again, once" if again else "; stopped there twice, not tried again"),
                 f"{short}: review stopped after {record['limit']} min{more}")] \
            + ([] if again else queue.drop_hidden(top, config, running, record.get("repo"), record.get("pr")))
    hooked = blocked.turn(top, config, sessions, name, record, now, failed)
    if hooked is not None:
        return hooked
    stuck = frozen.turn(top, config, sessions, name, record, now, failed)
    if stuck is not None:
        return stuck
    held = passend.claims_of(top, config, record["session"])
    if held and records.load(held[0], {}).get("head"):   # the head it reviews: a reopened session says so
        record["head"] = records.load(held[0], {})["head"]
    if record.get("begun") or held:                       # a private pass holds no claim
        record.pop("asking", None)
    elif (not record.get("asking") and now >= top.pause_after(record, ASK_MINUTES, config)   # nor paused, asleep
          and not working(name)):                         # Claude Code busy: it asks nothing
        record["asking"] = stamp(now)                     # e.g. Claude Code asks whether you trust a new folder
        return [(f"{tag}: {what} may be waiting for your answer; {'not begun' if private else 'no claim'} "
                 f"{ASK_MINUTES} min after its start (tmux {name})", f"{short}: the review may be waiting for your answer")]
    return go_on(config, name, record, now, tag, what)


def working(name: str) -> bool:
    """True when tmux `name`'s window shows Claude Code at work: its spinner line says "esc to interrupt"."""
    return WORKING in paneinput.screen(name)


def go_on(config: Dict[str, Any], name: str, record: Dict[str, Any], now: datetime, tag: str, what: str) -> List[Said]:
    """A running pass on Opus, alone, idle with its steps still open and not waiting for your answer: one message
    naming them (keepgoing.nudge()), at most keepgoing.LIMIT a pass; none while its status says it waits for
    something. What to log."""
    if record.get("asking") or frozen.still(record):
        return []
    items = keepgoing.review_items(records.home(config, name, "status"))
    sent = keepgoing.nudge(config, record, name, items, now) if items else None
    if sent is None:
        return []
    return [(f"{tag}: {what} went idle with its steps open; told to go on with {items} "
             f"({record['nudged']} of {keepgoing.LIMIT}, {sent}) (tmux {name})", None)]


def last_screen(config: Dict[str, Any], name: str, server: Optional[str], how: Optional[str]) -> str:
    """Why a session ended, as far as tmux tells it: how (tmux.dead()) and the last SCREEN_LINES lines of its screen
    (its window kept them; a run of empty lines as one), else what each server listed when the session was gone. Kept in
    <state_dir>/background/<name>/last-screen.txt for the error's details."""
    if server:
        shown = tmux.run("capture-pane", "-p", "-t", f"={name}:", "-S", f"-{SCREEN_LINES}", server=server).stdout
        lines: List[str] = []
        for line in shown.strip("\n").split("\n") if shown.strip() else []:
            if line.strip() or (lines and lines[-1]):
                lines.append(line.rstrip())
        lines = lines[-SCREEN_LINES:]
        text = f"Claude Code {how} (tmux -L {server}). " + (
            "The last lines of its screen:\n" + "\n".join(lines) if lines else "Its screen was empty.")
    else:
        listed = []
        for where in (tmux.SERVER, tmux.OLD_SERVER):
            found = tmux.run("list-sessions", "-F", "#{session_name}", server=where)
            names = found.stdout.split() if found.returncode == 0 else []
            listed.append(f"tmux -L {where} list-sessions: " + (", ".join(names) or "none"))
        text = (f"The session was gone: no tmux server had {name} (it was closed, or its server ended). "
                + "; ".join(listed) + ".")
    path = records.home(config, name, "last-screen.txt")
    try:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            out.write(text + "\n")
    except OSError:
        pass
    return text


def refused(top: Top, config: Dict[str, Any], record: Dict[str, Any]) -> None:
    """The steps Claude Code refused in this session, each in errors.log once, named by its pass's kind (the top's
    told_refusals(), bin/refusals.py)."""
    top.told_refusals(config, record, queue.noun(record), passend.repo_of(config, record))


def failed(top: Top, config: Dict[str, Any], record: Dict[str, Any], severity: str, message: str, detail: str,
           hint: str) -> None:
    """A pass that ended badly, in errors.log (the Errors panel): marked recovered when a pass of its repo finishes."""
    repo = passend.repo_of(config, record)
    top.report(top.SOURCE, severity, message, detail=detail, fix_hint=hint, state_dir=config["state_dir"],
               link=pr_url(repo, int(record["pr"])) if repo else None, repo=record["repo"])


def recheck_ended(top: Top, config: Dict[str, Any], record: Dict[str, Any]) -> Optional[str]:
    """A finished pass's window that closed while a pass you asked for there (a recheck) still held a claim: that
    claim released and its lock dismissed, as Stop does, so the PR is not left blocked. None when no recheck ran,
    else passend.end_pass()'s note."""
    if not passend.claims_of(top, config, record["session"]):
        return None
    return passend.end_pass(top, config, record, "closed")
