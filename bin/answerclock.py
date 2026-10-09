#!/usr/bin/python3
"""Every message gets an answer or turns red. An item told to your session (a finding, a failing check) that it has
not answered since, by a reply, `ack` or `not-mine` (bin/thread/answers.py), is owed by your side; your session's
question the review has not answered is owed by the review's side (thread.waiting(): only on the finding it was about,
never on a new one a later review gave the same id). Only items open now count: a finding still open (not marked, not
gone to you: bin/settle/), a check that still fails (bin/checktell.py). Per item and telling:

- after NUDGE: one reminder, a message to that side (thread.NUDGE: carried as any other, bin/threadcarry.py), the
  items due in one message; the review's quotes your session's messages that wait. Your side gets none when PR
  Watch's own session takes the PR instead (bin/takeover.py: the PR's Auto-fix on, a session of yours told);
- after STUCK: the item turns red on the card ("Stuck 22 min: API-12 has not answered · nudged at 15:02",
  bin/owners.py) and one notification says so, by the app's rule (Notifications switch, working hours).

An item told again starts over; an answered or closed one leaves the clock.

The review's side waits while a pass of the PR runs: your session's messages reach it once the pass ends. Your side
waits while you stopped telling its session (Stop telling on the card): nothing reaches it, so it owes nothing.

Kept in <state_dir>/answerclock.json: {"<repo>#<PR>": {"you" | "review": {"nudged": {item id: when it was told},
"nudged_when": {item id: when it was reminded}, "stuck": {item id: when it was told}}}}.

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
import prwatch  # noqa: E402
import threadreview  # noqa: E402
from core import files, pagelink  # noqa: E402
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

def due_after(owed, done, after, now):
    """The items owed for `after` or longer that `done` ({id: when told}) has not had for this telling, oldest first."""
    return sorted((one for one, at in owed.items() if done.get(one) != at
                   and now - prwatch.parse_stamp(at) >= after), key=lambda one: (owed[one], one))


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


def tick(config, key, entry, kept, now):
    """One PR's clocks moved on: (its clocks now, what to log)."""
    repo_name, number = thread.pr_of(key)
    if not any(owes(entry) for owes in SIDES.values()):   # nothing owed: no file read
        return {}, []
    still, clocks, said = owners.open_now(config, repo_name, number), {}, []
    for side, owes in SIDES.items():
        if WAITS[side](config, repo_name, number):
            if kept.get(side):
                clocks[side] = kept[side]
            continue
        owed = {one: at for one, at in owes(entry).items() if one in still}
        clock = kept.get(side) or {}
        nudged = {one: at for one, at in (clock.get("nudged") or {}).items() if owed.get(one) == at}
        when = {one: at for one, at in (clock.get("nudged_when") or {}).items() if one in nudged}
        late = {one: at for one, at in (clock.get("stuck") or {}).items() if owed.get(one) == at}
        remind_ids = due_after(owed, nudged, NUDGE, now)
        if remind_ids and side == "you" and taken_over(config, repo_name, number, remind_ids):
            remind_ids = []                               # PR Watch's own session takes it instead
        if remind_ids:
            remind(config, repo_name, number, side, entry, remind_ids, owed[remind_ids[0]], now)
            nudged.update({one: owed[one] for one in remind_ids})
            when.update({one: now.strftime(prwatch.STAMP) for one in remind_ids})
            said.append(f"{repo_name} #{number}: reminded {name_of(config, repo_name, number, side)} of "
                        f"{items(remind_ids)} (no answer in {int(NUDGE.total_seconds() // 60)} min)")
        stuck_ids = due_after(owed, late, STUCK, now)
        if stuck_ids:
            minutes = int((now - prwatch.parse_stamp(owed[stuck_ids[0]])).total_seconds() // 60)
            stuck(config, repo_name, number, side, stuck_ids, minutes, now)
            late.update({one: owed[one] for one in stuck_ids})
            said.append(f"{repo_name} #{number}: stuck, {name_of(config, repo_name, number, side)} has not answered "
                        f"{items(stuck_ids)}")
        if nudged or late:
            clocks[side] = {"nudged": nudged, "nudged_when": when, "stuck": late}
    return clocks, said


def due(config, now):
    """The turn (bin/threadcarry.py's): each PR's clocks moved on, reminders said, notifications sent. Returns what
    to log; a failure is one warning, never the turn's."""
    try:
        kept, said, clocks = read(config), [], {}
        for key, entry in thread.read(config["state_dir"]).items():
            if thread.pr_of(key)[0] is None:
                continue
            clocks[key], lines = tick(config, key, entry, kept.get(key) or {}, now)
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
