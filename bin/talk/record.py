"""Each PR's talk, <state_dir>/talk.json: what your session and the review say about its findings, and what pr-watch
tells your session, one message after the other; how far each side was given its messages.

    {"<repo>#<PR>": {"log": [message, …], "given": {"review": n, "you": n}, "giving": when a run took it,
                     "told": {finding id: when it went to your session}, "folders": [folder, …],
                     "nobody": why the review does not have your session's last messages}}

A message: {"at", "from", "to", "ids", "text", "kind", "who"}. from: YOU (the Claude session on the PR's branch),
REVIEW (the session of its private review) or PR_WATCH; to: YOU or REVIEW; ids: the findings it is about; kind: REPLY
(said with the reply command: shown under each finding it names), RESULT (a private review's result) or MARK (a
mark set on the card); who: the name the card shows for its sender."""
import json
import os
import re
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.clock import STAMP, parse_stamp  # noqa: E402

FILE = "talk.json"                                     # in the state folder
YOU, REVIEW, PR_WATCH = "you", "review", "pr-watch"    # who says it
REPLY, RESULT, MARK = "reply", "result", "mark"        # the kinds of message: only a reply shows under a finding
FOLDERS = 5                                            # the folders kept where your session sits, newest first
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
    """{"<repo>#<PR>": its talk}; {} when there is none, or the file does not read."""
    try:
        with open(path(state_dir)) as source:
            data = json.load(source)
    except (OSError, ValueError):
        return {}
    return {key: value for key, value in data.items() if isinstance(value, dict)} if isinstance(data, dict) else {}


def of(state_dir, repo_name, number):
    return read(state_dir).get(key_of(repo_name, number)) or {}


def change(state_dir, repo_name, number, update):
    """update(talk) changes one PR's talk in place, under the file's lock (the page's presses, the timer's turns and
    the sessions' reply commands write side by side); its answer is returned. The file is written only when the talk
    changed (the page redraws when it does: dashboard/watched.py), and a talk left empty goes."""
    with files.locked(path(state_dir)):
        data, key = read(state_dir), key_of(repo_name, number)
        before = json.dumps(data, sort_keys=True)
        talk = data.setdefault(key, {})
        answer = update(talk)
        if not talk:
            del data[key]
        if json.dumps(data, sort_keys=True) != before:
            files.write_json(path(state_dir), data)
    return answer


def stamp(moment):
    return moment.strftime(STAMP)


# ---------- what is said ----------

def say(state_dir, repo_name, number, sender, to, ids, text, at, kind=REPLY, who=None):
    """One message at the end of the PR's talk; returns it."""
    message = {"at": stamp(at), "from": sender, "to": to, "ids": [str(one) for one in ids], "text": str(text).strip(),
               "kind": kind, "who": who or sender}
    change(state_dir, repo_name, number, lambda talk: talk.setdefault("log", []).append(message))
    return message


def asks(text):
    """True for a message that waits for an answer: a question or a request ("fixed locally" asks the review to read
    it); "noted, ready to push" asks nothing."""
    return any(re.search(pattern, text, re.I) for pattern in ASKS)


def threads(talk):
    """{finding id: [{"who", "at", "text"}, …]}: the replies that name it, oldest first."""
    found = {}
    for message in talk.get("log") or []:
        if message.get("kind") == REPLY:
            for one in message.get("ids") or []:
                found.setdefault(one, []).append({key: message.get(key) for key in ("who", "at", "text")})
    return found


def waiting(talk):
    """{finding id: since when}: the findings whose last reply is your session's and asks something, so it waits for
    the review's answer."""
    last = {}
    for message in talk.get("log") or []:
        if message.get("kind") == REPLY:
            for one in message.get("ids") or []:
                last[one] = message
    return {one: message["at"] for one, message in last.items() if message.get("from") == YOU and asks(message["text"])}


# ---------- what goes to each side ----------

def due(talk, side):
    """(the messages to `side` not given to it yet, where they end): the run gives them, then given() moves past."""
    log = talk.get("log") or []
    start = (talk.get("given") or {}).get(side, 0)
    return [message for message in log[start:] if message.get("to") == side], len(log)


def given(state_dir, repo_name, number, side, upto):
    """`side` has had the messages up to `upto` (never back)."""
    def move(talk):
        if upto > (talk.get("given") or {}).get(side, 0):
            talk.setdefault("given", {})[side] = upto
    change(state_dir, repo_name, number, move)


def claim(state_dir, repo_name, number, now, again=AGAIN):
    """True for the one run that takes the PR's talk now (two turns side by side start one); a run that said nothing
    by `again` (its process died) is taken again."""
    def take(talk):
        if talk.get("giving") and now < parse_stamp(talk["giving"]) + again:
            return False
        talk["giving"] = stamp(now)
        return True
    return change(state_dir, repo_name, number, take)


def release(state_dir, repo_name, number):
    change(state_dir, repo_name, number, lambda talk: talk.pop("giving", None))


def told(state_dir, repo_name, number, ids, at):
    """These findings went to your session at `at`: each waits for its answer (unanswered())."""
    if ids:
        change(state_dir, repo_name, number,
               lambda talk: talk.setdefault("told", {}).update({str(one): stamp(at) for one in ids}))


def untold(state_dir, repo_name, number, ids):
    """These findings did not reach your session after all (its message was not delivered): Send is back for them."""
    def forget(talk):
        for one in ids:
            (talk.get("told") or {}).pop(str(one), None)
    if ids:
        change(state_dir, repo_name, number, forget)


def unanswered(talk):
    """{finding id: when it went}: the findings told to your session that no reply of it named since."""
    replies = [message for message in talk.get("log") or [] if message.get("kind") == REPLY
               and message.get("from") == YOU]
    return {one: at for one, at in (talk.get("told") or {}).items()
            if not any(one in message.get("ids", []) and message["at"] >= at for message in replies)}


def nobody(state_dir, repo_name, number, why):
    """Why the review does not have your session's last messages, in the card's words ("" once it has): the card
    says it."""
    change(state_dir, repo_name, number, lambda talk: talk.update(nobody=why) if why else talk.pop("nobody", None))


def seen_in(state_dir, repo_name, number, folder):
    """Your session sits in `folder`: kept newest first, where the review may read your fixes before a push."""
    def keep(talk):
        talk["folders"] = [folder, *[one for one in talk.get("folders") or [] if one != folder]][:FOLDERS]
    change(state_dir, repo_name, number, keep)


def drop(state_dir, keys):
    """The talk of these PRs ("<repo>#<PR>": merged or closed) goes. Returns the keys dropped."""
    if not keys or not os.path.exists(path(state_dir)):
        return []
    with files.locked(path(state_dir)):
        data = read(state_dir)
        dropped = sorted(set(keys) & set(data))
        if dropped:
            files.write_json(path(state_dir), {key: value for key, value in data.items() if key not in dropped})
    return dropped
