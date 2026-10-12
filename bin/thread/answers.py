"""What your session answered about the items told to it, beside its replies (record.py): "ack" (taking it) or "not
mine" with why, per item, by the session that ran the command. An item told and answered none of the three ways
(reply, ack, not mine) since is owed: bin/answerclock.py nudges it after 10 min and shows it stuck after 20.

    talk.json's "<repo>#<PR>": {…, "answers": {item id: {"word", "who", "session", "at", "why"}}}

An item is a finding's id ("f1"), a failing check's ("check:test") or a teammate's comment's label ("c14701":
answered, never owed: it is told outside "told", bin/teamcarry.py)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from thread import record  # noqa: E402

ACK, NOT_MINE = "ack", "not mine"                      # the words a session answers with
CHECK = "check:"                                       # a failing check's item id: "check:<its name>"


def answer(state_dir, repo_name, number, ids, word, who, session, at, why=""):
    """Your session's word on these items, kept per item (a newer one replaces it)."""
    said = {"word": word, "who": who, "session": session, "at": record.stamp(at), "why": str(why or "").strip()}
    record.change(state_dir, repo_name, number,
                  lambda entry: entry.setdefault("answers", {}).update({str(one): dict(said) for one in ids}))


def answers(entry):
    """{item id: {"word", "who", "session", "at", "why"}} of a PR's threads."""
    return entry.get("answers") or {}


def owed(entry):
    """{item id: when it was told}: the items told to your session that it has not answered since, by a reply, an ack
    or a not-mine."""
    said = answers(entry)
    return {one: at for one, at in record.unanswered(entry).items() if (said.get(one) or {}).get("at", "") < at}


def check_id(name):
    return f"{CHECK}{name}"


def is_check(one):
    """True for a failing check's item id, "check:<name>"."""
    return str(one).startswith(CHECK)
