"""Each PR's threads, <state_dir>/talk.json: what your session and the review reply about its findings, and what
pr-watch tells your session, one message after the other; how far each side was given its messages. The file keeps
the name it had before threads: a pass running across an update on the version it started on (bin/jobfiles.py) still
writes it at its end, and what an older version kept reads on.

    {"<repo>#<PR>": {"log": [message, …], "given": {"review": n, "you": n}, "giving": when a run took it,
                     "told": {finding id: when it went to your session},
                     "nobody": why the review does not have your session's last messages,
                     "raised": {finding id: when a review raised a new finding of an id with replies about it},
                     "askedAgain": when the questions a closed window of the review owed went to it again,
                     "endedByYou": when you ended a window of the review that owed your session an answer}}

A message: {"at", "from", "to", "ids", "text", "kind", "who"}, and "diff" or "folder" when your session's reply named
where its fix is (the reply command's --diff, else its --folder or the folder it ran in: bin/fixplace.py). from: YOU
(the Claude session on the PR's branch), REVIEW (the session of its private review) or PR_WATCH; to: YOU, REVIEW, or
PR_WATCH (your session's word on a failing check: kept for the card, given to nobody); ids: the findings it is about
(or teammates' comments, c<id>, or failing checks, check:<name>); kind: REPLY (said with the reply command: shown under
each finding it names), RESULT (a private review's result), MARK (a mark set on the card), SETTLE (a debate gone to the
person, or the person's pick: bin/settle/), COMMENT (a teammate's comment on GitHub, told with the PR's Auto-fix on:
bin/teamcarry.py), CHECK (a failing check of your PR), NUDGE (an item that waits for an answer: bin/answerclock.py),
REBASE (pr-watch rebased the PR, or skipped it: bin/rebasetell.py; it asks no answer) or CLEAR (a private review's result
with nothing open, keeping the "head" it reviewed: it asks no answer, bin/threadsays.py);
who: the name the card shows for its sender, the session that ran the command (bin/core/caller.py). A reply of your side
keeps "session", the id of that session when known; the review's answer to it keeps that id as "for" (asker()), and
"went" once it went to that session (bin/threadsender.py): due() passes it. What your session answered per item
beside its replies: answers.py."""
import json
import os
import re
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.clock import STAMP, parse_stamp  # noqa: E402

FILE = "talk.json"                                     # in the state folder: its name before threads, kept
YOU, REVIEW, PR_WATCH = "you", "review", "pr-watch"    # who says it
REPLY, RESULT, MARK, SETTLE = "reply", "result", "mark", "settle"   # the kinds: only a reply shows under a finding
COMMENT = "comment"                                    # a teammate's comment on GitHub, for your session
PUSH = "push"                                          # Auto-push's: push the settled fixes, then post the replies
NUDGE = "nudge"                                        # an item told and not answered for 10 min (bin/answerclock.py)
CHECK = "check"                                        # a failing check of your PR, for your session (bin/checksession/checktell.py)
REBASE = "rebase"                                      # pr-watch rebased the PR or skipped it (bin/rebasetell.py)
CLEAR = "clear"                                        # a private review's result with nothing open (bin/threadsays.py)
CHANGE = "change"                                      # a change the ticket's session hands the fix session (bin/handed/)
ASKED = (REPLY, SETTLE, NUDGE, CHANGE)                 # what goes to your session also with its Auto-fix off
ASKS = (r"\?", r"\bfixed\b", r"\bplease\b", r"\bcan you\b", r"\bcould you\b")   # a message that waits for an answer
AGAIN = timedelta(minutes=10)                          # a run that said nothing by then (its process died): again


def path(state_dir):
    return os.path.join(state_dir, FILE)


def key_of(repo_name, number):
    return f"{repo_name}#{int(number)}"


def pr_of(key):
    """(repo short name, PR number) of a key_of(), or (None, None) for one that is not."""
    repo_name, _, number = str(key).rpartition("#")
    return (repo_name, int(number)) if repo_name and number.isdigit() else (None, None)


def read(state_dir):
    """{"<repo>#<PR>": its threads}; {} when there is none, or the file does not read."""
    return files.read_tables(path(state_dir))


def of(state_dir, repo_name, number):
    return read(state_dir).get(key_of(repo_name, number)) or {}


def change(state_dir, repo_name, number, update):
    """update(entry) changes one PR's threads in place, under the file's lock (the page's presses, the timer's turns
    and the sessions' reply commands write side by side); its answer is returned. The file is written only when they
    changed (the page redraws when it does: dashboard/watched.py), and an entry left empty goes."""
    with files.locked(path(state_dir)):
        data, key = read(state_dir), key_of(repo_name, number)
        before = json.dumps(data, sort_keys=True)
        entry = data.setdefault(key, {})
        answer = update(entry)
        if not entry:
            del data[key]
        if json.dumps(data, sort_keys=True) != before:
            files.write_json(path(state_dir), data)
    return answer


def stamp(moment):
    return moment.strftime(STAMP)


# ---------- what is said ----------

def say(state_dir, repo_name, number, sender, to, ids, text, at, kind=REPLY, who=None, diff="", session="",
        goes_to="", folder="", head=""):
    """One message at the end of the PR's threads, with the diff it came with (kept apart from its text) or the folder
    it names for its fix, the session that sent it and the one its answer goes to, when known, or the head a review's
    result is of; returns it."""
    message = {"at": stamp(at), "from": sender, "to": to, "ids": [str(one) for one in ids], "text": str(text).strip(),
               "kind": kind, "who": who or sender}
    if str(diff or "").strip():
        message["diff"] = str(diff).strip("\n")
    message.update({key: value for key, value in (("session", session), ("for", goes_to), ("folder", folder),
                                                  ("head", head)) if value})
    change(state_dir, repo_name, number, lambda entry: entry.setdefault("log", []).append(message))
    return message


def asker(entry, ids):
    """The session id kept on your side's last reply about one of `ids`: the review's answer goes back to it.
    None when that reply came from a session not known, or there is none."""
    last = None
    for message in entry.get("log") or []:
        if message.get("kind") == REPLY and message.get("from") == YOU and set(about(entry, message)) & set(ids):
            last = message
    return (last or {}).get("session") or None


def asks(text):
    """True for a message that waits for an answer: a question or a request ("fixed locally" asks the review to read
    it); "noted, ready to push" asks nothing."""
    return any(re.search(pattern, text, re.I) for pattern in ASKS)


def threads(entry):
    """{finding id: [{"who", "at", "text", "from"}, …]}: the replies about it (about()), oldest first, each with its
    "diff" when it came with one: not those about an earlier finding of the same id."""
    found = {}
    for message in entry.get("log") or []:
        if message.get("kind") == REPLY:
            for one in about(entry, message):
                said = {key: message.get(key) for key in ("who", "at", "text", "from")}
                found.setdefault(one, []).append({**said, "diff": message["diff"]} if message.get("diff") else said)
    return found


def about(entry, message):
    """The ids a reply is about: those of the findings that have them now, not of an earlier finding whose id a review
    raised again since (reviewed())."""
    raised = entry.get("raised") or {}
    return [one for one in message.get("ids") or [] if message.get("at", "") >= raised.get(one, "")]


def waiting(entry):
    """{finding id: since when}: the findings whose last reply is your session's to the review and asks something, so
    it waits for the review's answer. Your session's word on a failing check goes to no review: it waits for nothing."""
    last = {}
    for message in entry.get("log") or []:
        if message.get("kind") == REPLY:
            for one in about(entry, message):
                last[one] = message
    return {one: message["at"] for one, message in last.items()
            if message.get("from") == YOU and message.get("to") == REVIEW and asks(message["text"])}


def questions(entry, ids, upto=None):
    """Your session's replies to the review on these findings since the review last answered each, oldest first (what
    waiting() waits on); upto: only those before that place in the log (given to the review already)."""
    log, since = (entry.get("log") or [])[:upto], {str(one): [] for one in ids}
    for place, message in enumerate(log):
        if message.get("kind") == REPLY:
            for one in set(about(entry, message)) & set(since):
                mine = message.get("from") == YOU and message.get("to") == REVIEW
                since[one] = since[one] + [place] if mine else []
    return [log[place] for place in sorted({place for places in since.values() for place in places})]


# ---------- what goes to each side ----------

def due(entry, side):
    """(the messages to `side` not given to it yet, where they end): the run gives them, then given() moves past. One
    that went to the session it answers (went()) is not given again."""
    log = entry.get("log") or []
    start = (entry.get("given") or {}).get(side, 0)
    return [message for message in log[start:] if message.get("to") == side and not message.get("went")], len(log)


def went(state_dir, repo_name, number, messages):
    """These messages (due()'s) went to the session whose reply they answer: due() passes them from now on."""
    def mark(entry):
        for message in entry.get("log") or []:
            if message in messages:
                message["went"] = True
    if messages:
        change(state_dir, repo_name, number, mark)


def given(state_dir, repo_name, number, side, upto):
    """`side` has had the messages up to `upto` (never back)."""
    def move(entry):
        if upto > (entry.get("given") or {}).get(side, 0):
            entry.setdefault("given", {})[side] = upto
    change(state_dir, repo_name, number, move)


def claim(state_dir, repo_name, number, now, again=AGAIN):
    """True for the one run that takes the PR's threads now (two turns side by side start one); a run that said nothing
    by `again` (its process died) is taken again."""
    def take(entry):
        if entry.get("giving") and now < parse_stamp(entry["giving"]) + again:
            return False
        entry["giving"] = stamp(now)
        return True
    return change(state_dir, repo_name, number, take)


def release(state_dir, repo_name, number):
    change(state_dir, repo_name, number, lambda entry: entry.pop("giving", None))


def reviewed(state_dir, repo_name, number, findings, at):
    """A review of the PR recorded `findings` at `at` (a stamp: its pass's end, or its add). It numbers new findings
    on from the highest id its record still has, open or fixed, so once f1 has left both lists a new finding may be f1
    again: what was said about the earlier one is not owed on it. Its telling and your session's answer to it go
    (unanswered(), answers.py); one with replies about it (threads()) is raised again at `at`, and those replies were
    about the earlier finding (about()): its thread on the card starts empty."""
    new = {str(item.get("id")) for item in findings or [] if isinstance(item, dict) and item.get("since") == "new"}

    def raise_again(entry):
        for one in new:
            for kept in ("told", "answers"):
                (entry.get(kept) or {}).pop(one, None)
        raised_in(entry, new, at)
    if new:
        change(state_dir, repo_name, number, raise_again)


def anew(state_dir, repo_name, number, ids, at):
    """These items came again at `at` (a check that fails anew: bin/checksession/checktell.py): what was said about them before was
    about the earlier failure (about()), and the card shows none of it under the new one."""
    change(state_dir, repo_name, number, lambda entry: raised_in(entry, ids, stamp(at)))


def raised_in(entry, ids, at):
    """Of these ids, those with replies about them are raised again at `at` (a stamp): those replies were about the
    earlier item of the id."""
    again = {one: at for one in set(ids) & set(threads(entry))}
    if again:
        entry.setdefault("raised", {}).update(again)


def told(state_dir, repo_name, number, ids, at):
    """These findings went to your session at `at`: each waits for its answer (unanswered())."""
    if ids:
        change(state_dir, repo_name, number,
               lambda entry: entry.setdefault("told", {}).update({str(one): stamp(at) for one in ids}))


def untold(state_dir, repo_name, number, ids):
    """These findings did not reach your session after all (its message was not delivered): Send is back for them."""
    def forget(entry):
        for one in ids:
            (entry.get("told") or {}).pop(str(one), None)
    if ids:
        change(state_dir, repo_name, number, forget)


def unanswered(entry):
    """{finding id: when it went}: the findings told to your session that no reply of it named since."""
    replies = [message for message in entry.get("log") or [] if message.get("kind") == REPLY
               and message.get("from") == YOU]
    return {one: at for one, at in (entry.get("told") or {}).items()
            if not any(one in message.get("ids", []) and message["at"] >= at for message in replies)}


def asked_again(state_dir, repo_name, number, at):
    """The questions a closed window of the review owed went to the review again at `at` (bin/reviewowes.py)."""
    change(state_dir, repo_name, number, lambda entry: entry.update(askedAgain=stamp(at)))


def ended_by_you(state_dir, repo_name, number, at):
    """You ended a window of the review at `at`: what it owed then is not asked again (bin/reviewowes.py)."""
    change(state_dir, repo_name, number, lambda entry: entry.update(endedByYou=stamp(at)))


def nobody(state_dir, repo_name, number, why):
    """Why the review does not have your session's last messages, in the card's words ("" once it has): the card
    says it."""
    change(state_dir, repo_name, number, lambda entry: entry.update(nobody=why) if why else entry.pop("nobody", None))


def drop(state_dir, keys):
    """The threads of these PRs ("<repo>#<PR>": merged or closed) go. Returns the keys dropped."""
    return files.drop_keys(path(state_dir), keys)
