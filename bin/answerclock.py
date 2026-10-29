#!/usr/bin/python3
"""Every message gets an answer or turns red. An item told to your session (a finding, a failing check) that it has
not answered since, by a reply, `ack` or `not-mine` (bin/thread/answers.py), is owed by your side; your session's
question the review has not answered is owed by the review's side (thread.waiting(): only on the finding it was about,
never on a new one a later review gave the same id). Only items open now count: a finding still open (not marked, not
gone to you: bin/settle/), a check that still fails and that you moved to this session (bin/checksession/checktell.py;
a red required check otherwise has its own session: bin/checksession/). Per item and telling:

- after NUDGE: one reminder, a message to that side (thread.NUDGE: carried as any other, bin/threadcarry.py), the
  items due in one message; the review's quotes your session's messages that wait. Your side gets none when PR
  Watch's own session takes the PR instead (bin/takeover.py: the PR's Auto-fix on, a session of yours told);
- after STUCK: the item turns red on the card ("Stuck 22 min: API-12 has not answered · nudged at 15:02",
  bin/owners.py) and one notification says so, by the app's rule (Notifications switch, working hours).

Your side's session held by a prompt in its window (bin/promptwait.py: Claude Code's list says it waits) cannot answer
before you do: while it waits it gets no reminder and turns nobody red; its card has a call instead, notified once
(bin/needsyou.py). The items it held count again from the last time the prompt was seen (counted_from()).

An item told again starts over; an answered or closed one leaves the clock.

The review's side waits while a pass of the PR runs: your session's messages reach it once the pass ends. Your side
waits while you stopped telling its session (Stop telling on the card): nothing reaches it, so it owes nothing.

Kept in <state_dir>/answerclock.json: {"<repo>#<PR>": {"you" | "review": {"nudged": {item id: when it was told},
"nudged_when": {item id: when it was reminded}, "stuck": {item id: when it was told}, "held": {item id: when it was
told}, "held_until": when the prompt that held them was last seen}}}.

Why: the maintainer (2026-10-08), on two PRs whose findings and failing check sat for an hour: "I see yellow and red,
and I don't see anybody fixing it", then "ok" to the mockup's 10 min nudge and 20 min red.
"""
import os
import sys
import traceback
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devtell  # noqa: E402
import owners  # noqa: E402
import promptwait  # noqa: E402
import prwatch  # noqa: E402
import threadreview  # noqa: E402
from core import files, pagelink  # noqa: E402
from health import api as health  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
FILE = "answerclock.json"                              # in the state folder
NUDGE = timedelta(minutes=10)                          # one reminder
STUCK = timedelta(minutes=20)                          # red on the card, one notification
REMIND = ("{items} {verb} for your answer since {since} (UTC). Answer now, one command each: ack, not-mine \"<why>\" "
          "or a reply. At 20 minutes the card turns red and the person is told.")
REMIND_REVIEW = ("{items}: the dev session's {noun} {verb} for your answer since {since} (UTC). Answer with the "
                 "reply command, as before. The {noun}:\n\n{messages}")


def path(config):
    return os.path.join(config["state_dir"], FILE)


def read(config):
    return files.read_tables(path(config))


def of(config, repo_name, number):
    """{"you": clock, "review": clock} of one PR, each {"nudged", "nudged_when", "stuck"} while an item owed was
    reminded or turned stuck."""
    return read(config).get(thread.key_of(repo_name, number)) or {}


# ---------- what each side owes ----------

SIDES = {                                              # side: what it owes, {item id: when it was told or asked}
    "you": lambda entry: thread.owed(entry),
    "review": lambda entry: thread.waiting(entry),
}
TO = {"you": thread.YOU, "review": thread.REVIEW}       # who a reminder goes to


def items(ids):
    """"f5 and f6", "f1, f5 and f6"."""
    ids = list(ids)
    return ids[0] if len(ids) == 1 else f"{', '.join(ids[:-1])} and {ids[-1]}"


def reminder(side, entry, ids, since):
    """The reminder's words. The review's quotes the messages that wait: the window it reaches may never have had
    them (a new one, or one reopened after they went)."""
    if side == "you":
        return REMIND.format(items=items(ids), verb="waits" if len(ids) == 1 else "wait", since=since[11:16])
    asked = thread.questions(entry, ids)
    noun, verb = ("message", "waits") if len(asked) == 1 else ("messages", "wait")
    return REMIND_REVIEW.format(items=items(ids), noun=noun, verb=verb, since=since[11:16],
                                messages="\n\n".join(devtell.message_text(said) for said in asked))


def remind(config, repo_name, number, side, entry, ids, since, now):
    """The side's one reminder for these items, a message of the PR's threads."""
    thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, TO[side], ids,
               reminder(side, entry, ids, since), now, kind=thread.NUDGE, who="PR Watch")


def name_of(config, repo_name, number, side):
    """Who owes the answer, in the notification's words: the session told ("API-12"), or "the review"."""
    return devtell.who(config, repo_name, number) if side == "you" else "the review"


def stuck(config, repo_name, number, side, ids, minutes, now):
    """The one notification, by the app's rule: "#199 is stuck." and who has not answered what for how long."""
    repo = next((one for one in config.get("repos") or [] if one.get("name") == repo_name), None)
    prwatch.notify_by_rule(config, f"{name_of(config, repo_name, number, side)} has not answered {items(ids)} for "
                           f"{minutes} min.", url=prwatch.pr_url(repo, number) if repo else None,
                           card=repo and pagelink.card(repo_name, number), group=f"stuck {repo_name}#{int(number)}",
                           subtitle=f"#{int(number)} is stuck.", at=now)


# ---------- the turn ----------

def due_after(owed, done, after, now, start=None):
    """The items owed for `after` or longer (counted from start's {id: when}, else from when told) that `done` ({id:
    when told}) has not had for this telling, oldest first."""
    start = start or owed
    return sorted((one for one, at in owed.items() if done.get(one) != at
                   and now - prwatch.parse_stamp(start[one]) >= after), key=lambda one: (owed[one], one))


def counted_from(clock, owed):
    """{item id: when its clock counts from}: when it was told, or, for one a prompt held since that telling, the last
    time the prompt was seen. clock: one side's (of()); owed: {item id: when told}. The takeover's too
    (bin/takeover.py)."""
    held, until = clock.get("held") or {}, clock.get("held_until") or ""
    return {one: max(at, until) if held.get(one) == at else at for one, at in owed.items()}


def stopped(config, repo_name, number):
    """True while you stopped telling the session told about the PR."""
    tell = devtell.of(config, repo_name, number)
    return devtell.stopped_for(tell, (tell.get("told") or {}).get("session"))


def taken_over(config, repo_name, number, ids):
    """True when your session's silence on these items goes to PR Watch's own session, not to a reminder
    (bin/takeover.py)."""
    import takeover                                       # here: it imports this module
    return takeover.instead(config, repo_name, number, ids)


WAITS = {"review": lambda *pr: threadreview.busy(*pr),  # a pass of the PR runs: it answers once it ends
         "you": stopped}                               # you stopped telling your session


def prompted(config, repo_name, number, listed):
    """True while your session's prompt in its window holds it (bin/promptwait.py): its call is notified once, by
    needsyou.announce(), and the clock waits."""
    if not promptwait.waiting(config, repo_name, number, listed):
        return False
    import needsyou                                       # here: it imports this module, through bin/devstart.py
    needsyou.announce(config, repo_name, number, listed)
    return True


def taken(entry):
    """True when your session took an item of the PR (ack): nothing owed then, but a prompt may hold it."""
    return any(said.get("word") == thread.ACK for said in thread.answers_of(entry).values())


HELD = {"review": lambda *pr: False,                    # a prompt in its window holds the side: its clock waits, then
        "you": prompted}                               # counts again from when the prompt ends (counted_from())


def tick(config, key, entry, kept, now, listed=None):
    """One PR's clocks moved on: (its clocks now, what to log). listed: Claude Code's session list, or a function that
    gives it (read when a session was told and None)."""
    repo_name, number = thread.pr_of(key)
    if not any(owes(entry) for owes in SIDES.values()):   # nothing owed: no file read, but for an item it took: a
        if taken(entry):                                  # prompt may hold it while it works on it, still your call
            prompted(config, repo_name, number, listed)
        return {}, []
    still, clocks, said = owners.open_now(config, repo_name, number), {}, []
    for side, owes in SIDES.items():
        clock = kept.get(side) or {}
        if WAITS[side](config, repo_name, number):
            if clock:
                clocks[side] = clock
            continue
        owed = {one: at for one, at in owes(entry).items() if one in still}
        held = {one: at for one, at in (clock.get("held") or {}).items() if owed.get(one) == at}
        if HELD[side](config, repo_name, number, listed):
            clocks[side] = dict(clock, held={**held, **owed}, held_until=now.strftime(prwatch.STAMP))
            continue
        start = counted_from(dict(clock, held=held), owed)
        nudged = {one: at for one, at in (clock.get("nudged") or {}).items() if owed.get(one) == at}
        when = {one: at for one, at in (clock.get("nudged_when") or {}).items() if one in nudged}
        late = {one: at for one, at in (clock.get("stuck") or {}).items() if owed.get(one) == at}
        remind_ids = due_after(owed, nudged, NUDGE, now, start)
        if remind_ids and side == "you" and taken_over(config, repo_name, number, remind_ids):
            remind_ids = []                               # PR Watch's own session takes it instead
        if remind_ids:
            remind(config, repo_name, number, side, entry, remind_ids, owed[remind_ids[0]], now)
            nudged.update({one: owed[one] for one in remind_ids})
            when.update({one: now.strftime(prwatch.STAMP) for one in remind_ids})
            said.append(f"{repo_name} #{number}: reminded {name_of(config, repo_name, number, side)} of "
                        f"{items(remind_ids)} (no answer in {int(NUDGE.total_seconds() // 60)} min)")
        stuck_ids = due_after(owed, late, STUCK, now, start)
        if stuck_ids:
            minutes = int((now - prwatch.parse_stamp(owed[stuck_ids[0]])).total_seconds() // 60)
            stuck(config, repo_name, number, side, stuck_ids, minutes, now)
            late.update({one: owed[one] for one in stuck_ids})
            said.append(f"{repo_name} #{number}: stuck, {name_of(config, repo_name, number, side)} has not answered "
                        f"{items(stuck_ids)}")
        if nudged or late or held:
            clocks[side] = {"nudged": nudged, "nudged_when": when, "stuck": late,
                            **({"held": held, "held_until": clock["held_until"]} if held else {})}
    return clocks, said


def due(config, now, listed=None):
    """The turn (bin/threadcarry.py's): each PR's clocks moved on, reminders said, notifications sent. listed: the
    turn's Claude Code session list (health.once()), read here when None. Returns what to log; a failure is one
    warning, never the turn's."""
    try:
        kept, said, clocks, listed = read(config), [], {}, listed or health.once()
        for key, entry in thread.read(config["state_dir"]).items():
            if thread.pr_of(key)[0] is None:
                continue
            clocks[key], lines = tick(config, key, entry, kept.get(key) or {}, now, listed)
            said += lines
        clocks = {key: value for key, value in clocks.items() if value}
        if clocks != kept:
            with files.locked(path(config)):
                files.write_json(path(config), clocks)
        return said
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"PR Watch could not check who owes an answer: "
                       f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"])
        return []
