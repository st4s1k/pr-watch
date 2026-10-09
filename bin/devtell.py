#!/usr/bin/python3
"""pr-watch tells your PR's ticket's Claude session (bin/ticketsession.py) what the PR's threads have for it
(bin/thread/), through Claude Code's session messaging: with the PR's Auto-fix on (bin/myprs/), the open findings
when it is first found or when you turn it on, then each new review's result, a mark you set on the card and each answer
of the review (bin/threadcarry.py); off, only what you send from the card (Send to my session). Every message says how
to answer: one pr-watch command (bin/threadreply.py), which pr-watch types into the review's window. The message is
built here from fixed templates; the messenger sends it (bin/messenger.py: one short `claude -p` run).

Which session is told is the PR's ticket's own (bin/ticketsession.py). Each PR's telling, <state_dir>/tell.json:
{"<repo>#<PR>": {stopped: the one you stopped telling (stopped_for(): nothing about the PR goes to it, by itself or by
a press, until you pick it again), owed: a line owed to it ("stop"), findings: the ids a Send press owes it, told:
{session, name, pid: the process it went to, at, what, status, notice, log, ids, pressed: it carried a Send press},
refused: {session: {name, at, why, ids, word}}: the sessions that said "not mine" or let the PR go
(bin/answers.py, bin/claims.py): nothing more goes to them}}. A message sent that its session's log did not take
within DELIVERY s is "not delivered" (settle()). Every message says how to claim the PR and how to answer: ack,
not-mine or a reply.
"""
import json
import os
import shlex
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from myprs import api as myprs  # noqa: E402
import devsession  # noqa: E402
import findingwords  # noqa: E402
from health import api as health  # noqa: E402
import messenger  # noqa: E402
import prwatch  # noqa: E402
from core import files  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
FILE = "tell.json"                                     # in the state folder
DELIVERY = 120                                         # s for a sent message to reach its session's log
TOOK = ("sent", "delivered", "held", "prompt")         # told: its hook's line is not needed
CTL = os.path.join(HERE, "pr-watch-ctl.sh")            # the reply command: pr-watch-ctl.sh reply …
UNNAMED = "an unnamed session"                         # a session Claude Code's list gives no name
FAILED = "Tell again on its My PRs card sends the open findings once more; Copy as prompt gives them as text."
HEAD = "pr-watch, {repo} #{pr} ({branch})"
ANSWER = ("Answer each finding with one command: {command} <id> \"<what you say>\" (several: f1,f3). pr-watch types "
          "it into the review's window and brings its answer here. A question, or \"fixed locally\", waits for the "
          "review's answer; \"noted\" asks nothing. A diff never goes in the text: add --diff <file> (--diff -: "
          "from stdin, as in git diff --staged | … --diff -); its card folds it to one line.")
PROTOCOL = ("Answer this message within 10 minutes, one command: {ack} (taking it), {not_mine} \"<why>\" (not your "
            "PR: PR Watch asks the person where it goes and tells you nothing more about it) or a reply. No answer: "
            "one reminder at 10 minutes, and at 20 the card turns red. {claim} makes this PR yours, so PR Watch tells "
            "you and only you; {unclaim} lets it go.")
STOP = "{head}: pr-watch stops telling you about this PR (Stop telling on its My PRs card; Tell again there resumes)."
COMMENT = "{label} · {place}{outdated} · {what} · {url}\n{text}"
TEAMMATE = ("A message \"on GitHub\" is a teammate's comment on the PR, not one of the review's findings: do what it "
            "asks in this checkout, run the repo's tests and stage what you changed (git add); {ends} Then say what "
            "you did with each comment, one command each: {command} <c-id> fixed|\"your call\"|\"not changed\" "
            "\"<why, one line>\" [--reply \"<your reply to the teammate>\"]. fixed: changed and staged; your call: "
            "only your user can decide it (say why); not changed: say why. A --reply shows under the comment on the My "
            "PRs card, with Post, until a reply of yours is on GitHub. {threads}{post}")
# the replies you drafted; True: the PR's Auto-push on, pr-watch says when to post a fix's after your session's push
POSTS = {False: "",
         True: " Once your push is seen, pr-watch tells you to post the replies you drafted to the comments it fixed."}


def path(config):
    return os.path.join(config["state_dir"], FILE)


def read(config):
    try:
        with open(path(config)) as source:
            data = json.load(source)
        return {key: value for key, value in data.items() if isinstance(value, dict)} if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def of(config, repo_name, number):
    return read(config).get(thread.key_of(repo_name, number)) or {}


def change(config, repo_name, number, changes):
    """One PR's telling updated with `changes` (None removes a field), under its file's lock."""
    with files.locked(path(config)):
        data = read(config)
        kept = data.setdefault(thread.key_of(repo_name, number), {})
        kept.update(changes)
        data[thread.key_of(repo_name, number)] = {key: value for key, value in kept.items() if value is not None}
        prwatch.write_json(path(config), data)


def told_it(config, repo_name, number, session):
    """True when pr-watch told this session about the PR (a message it took, or held for its approval)."""
    told = of(config, repo_name, number).get("told") or {}
    return told.get("session") == session and told.get("status") in TOOK


def heard(config, repo_name, number, session, now):
    """The hook told this session at its prompt, the first told about this PR: pr-watch brings the next messages to
    it, not the findings again."""
    if not of(config, repo_name, number).get("told"):
        change(config, repo_name, number, {"told": {"session": session, "at": now.strftime(prwatch.STAMP),
                                                    "what": "at its prompt", "status": "prompt"}})


def named(config, repo_name, number, session, name):
    """The session told about the PR runs under `name` now (a rename): the lines under its findings say it."""
    told = of(config, repo_name, number).get("told") or {}
    if told.get("session") == session and told.get("name") != name:
        change(config, repo_name, number, {"told": dict(told, name=name)})


def moved(config, old, new):
    """A session runs under a new id in the same process (/clear starts one): the stop you set on it follows it, on
    every PR, and so does what it was told before (the answer clock waits for it: bin/answerclock.py)."""
    with files.locked(path(config)):
        data = read(config)
        tells = [tell for tell in data.values() if tell.get("stopped") == old]
        for tell in tells:
            tell["stopped"] = new
            if (tell.get("told") or {}).get("session") == old:
                tell["told"]["session"] = new
        if tells:
            prwatch.write_json(path(config), data)


def drop(config, keys):
    """The telling of PRs merged or closed ("<repo>#<PR>") goes."""
    with files.locked(path(config)):
        data = read(config)
        if set(keys) & set(data):
            prwatch.write_json(path(config), {key: value for key, value in data.items() if key not in keys})


def who(config, repo_name, number):
    """Your side's name under a finding: the session pr-watch tells about the PR, else "your session"."""
    return (of(config, repo_name, number).get("told") or {}).get("name") or "your session"


# ---------- the words ----------

def head(repo_name, number, branch):
    return HEAD.format(repo=repo_name, pr=int(number), branch=branch or "its branch")


def ctl(word, repo_name, number):
    """A pr-watch-ctl.sh command about one PR as a session runs it: `<pr-watch-ctl.sh> <word> <repo> <pr>`."""
    return f"{shlex.quote(CTL)} {word} {repo_name} {int(number)}"


def command(repo_name, number):
    """The reply command as your session runs it: `<pr-watch-ctl.sh> reply <repo> <pr>`, then the id and the text."""
    return ctl("reply", repo_name, number)


def comment_command(repo_name, number):
    """Your session's word on a teammate's comment, as it runs it: `<pr-watch-ctl.sh> comment <repo> <pr>`, then the
    comment's label, the word and why (bin/commentreport.py)."""
    return ctl("comment", repo_name, number)


def answer(repo_name, number):
    """How to answer: per finding, then the protocol's ack, not-mine and claim."""
    return ANSWER.format(command=command(repo_name, number)) + "\n\n" + protocol(repo_name, number)


def protocol(repo_name, number):
    return PROTOCOL.format(ack=ctl("ack", repo_name, number), not_mine=ctl("not-mine", repo_name, number),
                           claim=ctl("claim", repo_name, number), unclaim=ctl("unclaim", repo_name, number))


def first(repo_name, number, review, branch, auto, ids=None, push=False):
    """The open findings (ids: those alone, sent from the card), for a session told the first time; push: it pushes
    the settled fixes itself (findingwords.ask())."""
    findings = [item for item in findingwords.open_findings(review) if ids is None or str(item.get("id")) in ids]
    count = ("" if ids is None else "sent from its My PRs card, ") + \
        f"{len(findings)} {'open ' if ids is None else ''}finding{'' if len(findings) == 1 else 's'}"
    return (f"{head(repo_name, number, branch)}: {count} of the private review at {str(review.get('head') or '')[:7]}."
            f"\n\n{findingwords.by_id(findings)}\n\n{findingwords.ask(auto, push)}\n\n{answer(repo_name, number)}")


def message_text(message):
    """One message of a thread as a session reads it: "review (f1): …", then the diff it came with."""
    ids, diff = message.get("ids") or [], message.get("diff")
    about = f" ({', '.join(ids)})" if ids else ""
    return (f"{message.get('who') or message.get('from')}{about}: {message['text']}"
            + (f"\n\nIts diff:\n```diff\n{diff}\n```" if diff else ""))


def carried(repo_name, number, branch, messages, auto, push=False):
    """The threads' messages to your side: the review's answers, a review's result, a mark set on the card, a debate
    gone to the person or their pick (alone with Auto-fix off: no "change nothing" line, the pick is their say),
    Auto-push's word (with it: no finding's line, it says itself to push now), a teammate's comment on GitHub (what to
    do with it and the command that says what was done; only those: no finding's line, no reply command)."""
    kinds = {one.get("kind") for one in messages}
    only_comments = kinds == {thread.COMMENT}
    alone = thread.PUSH in kinds or not auto and kinds == {thread.SETTLE}
    teammate = [TEAMMATE.format(command=comment_command(repo_name, number), ends=findingwords.ENDS[push],
                                threads=fixpush.THREADS, post=POSTS[push])] if thread.COMMENT in kinds else []
    ends = ([] if alone or only_comments else [findingwords.ask(auto, push)]) + teammate \
        + ([protocol(repo_name, number)] if only_comments else [answer(repo_name, number)])
    return (f"{head(repo_name, number, branch)}: {len(messages)} new message{'' if len(messages) == 1 else 's'} for "
            "you.\n\n" + "\n\n".join([message_text(one) for one in messages] + ends))


def comment(found):
    """A teammate's comment (bin/teamcomments/ told.untold()) as a message of its thread: (who, text): "<login> on
    GitHub", and its label (c<id>: your session's word names it), where, whether it opens a thread, its URL, then
    what it says."""
    return f"{found.get('by') or 'someone'} on GitHub", COMMENT.format(
        label=found.get("label") or "", place=teamcomments.place(found),
        outdated=" (outdated)" if found.get("outdated") else "", url=found.get("url") or "",
        what="a new thread" if found.get("opens") else "a reply in its thread", text=found.get("text") or "")


def stopped(repo_name, number, branch):
    return STOP.format(head=head(repo_name, number, branch))


# ---------- who said no ----------

def refuse(config, repo_name, number, target, now, why, ids, word):
    """The session said "not mine" for the PR (word) or let it go ("unclaimed"): nothing more goes to it about the PR,
    and PR Watch never picks it for it again. target: {session, name}."""
    with files.locked(path(config)):
        data = read(config)
        kept = data.setdefault(thread.key_of(repo_name, number), {})
        kept.setdefault("refused", {})[target["session"]] = {
            "name": target.get("name") or "an unnamed session", "at": now.strftime(prwatch.STAMP),
            "why": str(why or "").strip(), "ids": list(ids), "word": word}
        prwatch.write_json(path(config), data)


def welcome(config, repo_name, number, session):
    """The session claimed the PR, or you gave it to it: it takes what it said no to (refuse()) again."""
    with files.locked(path(config)):
        data = read(config)
        kept = data.get(thread.key_of(repo_name, number)) or {}
        if session in (kept.get("refused") or {}):
            kept["refused"].pop(session)
            prwatch.write_json(path(config), data)


def stopped_for(tell, session):
    """True when you stopped telling this session about the PR (Stop telling on its card): nothing goes to it, by
    itself or by a Send, until you pick it again (Tell it again, or Tell another session back to it)."""
    return bool(session) and tell.get("stopped") == session


def refused(tell, session):
    """What the session said when it refused the PR ({name, at, why, ids, word}), or None."""
    return (tell.get("refused") or {}).get(session) if session else None


# ---------- the send ----------

def size(session):
    path_of = health.transcript(session)
    try:
        return os.path.getsize(path_of) if path_of else None
    except OSError:
        return None


def remember(config, repo_name, number, target, now, what, status, notice=None, log=None, ids=(), pressed=False):
    """What was told, on the card: the findings it carried (`ids`) wait for an answer, and its folder, a clone of the
    PR's repo, is where the review may read your fixes. pressed: it carried a Send press (owed again if it missed)."""
    change(config, repo_name, number, {"told": {"session": target["session"], "name": target["name"],
                                                "pid": target.get("pid"), "at": now.strftime(prwatch.STAMP),
                                                "what": what, "status": status, "notice": notice or None, "log": log,
                                                "ids": list(ids) or None, "pressed": pressed or None}})
    if status in TOOK:
        thread.told(config["state_dir"], repo_name, number, ids, now)
        if target.get("cwd") and target.get("repo", repo_name) == repo_name:   # a ticket's PRs span repos
            thread.seen_in(config["state_dir"], repo_name, number, target["cwd"])


def record_told(config, repo_name, number, target, now, what, status, notice, log, ids=(), pressed=False):
    """What was told (remember()), in actions.log and Errors (report_told())."""
    remember(config, repo_name, number, target, now, what, status, notice, log, ids, pressed)
    report_told(config, repo_name, number, target["name"], what, status, notice)


def report_told(config, repo_name, number, name, what, status, notice, failed=FAILED, group="tell"):
    """A message to a session, in actions.log: a held one is an info in Errors (Claude Code's rule), a failed one a
    warning whose fix hint is `failed`; one record per PR and `group`."""
    name = name or "the session"
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: told {name} ({what}) through Claude Code's "
                                            f"messaging: {status}" + (f": {notice}" if notice else ""))
    group = f"{group} {repo_name}#{int(number)}"
    if status == "held":
        prwatch.report(SOURCE, "info", f"{repo_name} #{number}: pr-watch's message to {name} waits for your approval "
                       "there", fix_hint="Approve it in that session: Claude Code holds a message between sessions in "
                       "different permission modes. The next message still goes.", state_dir=config["state_dir"],
                       repo=repo_name, group=group)
    elif status in messenger.MISSED:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: pr-watch could not tell {name}: {notice}",
                       fix_hint=failed, state_dir=config["state_dir"], repo=repo_name, group=group)


def settle(config, now):
    """A message sent DELIVERY s ago: "delivered" once its session's log grew since, else "not delivered" (the findings
    it told wait for no answer: Send is back for them)."""
    due = lambda told: told.get("status") == "sent" and told.get("log") is not None \
        and now >= prwatch.parse_stamp(told["at"]) + timedelta(seconds=DELIVERY)   # noqa: E731
    if not any(due(tell.get("told") or {}) for tell in read(config).values()):
        return
    lost = []
    with files.locked(path(config)):                      # a run may tell meanwhile: only the record read here moves
        data = read(config)
        for key, tell in data.items():
            told = tell.get("told") or {}
            if due(told):
                told["status"] = "delivered" if (size(told["session"]) or 0) > told["log"] else "not delivered"
                lost += [(key, told.get("ids") or [])] if told["status"] == "not delivered" else []
        prwatch.write_json(path(config), data)
    for key, ids in lost:
        thread.untold(config["state_dir"], *thread.pr_of(key), ids)


# ---------- the card ----------

PRESSES = {"stop": "Stopped telling {name}: nothing more about this PR goes to it",
           "again": "Telling {name} again: the open findings go first"}
AGAIN_OFF = "Telling {name} again: Auto-fix is off for this PR, so Send to my session tells it"

def owe(config, repo_name, number, ids, paid=False):
    """A Send press on the card: these findings go to the ticket's session (also with Auto-fix off); paid: they
    went (or nobody is there to take them), and leave the list (a press meanwhile keeps its own)."""
    with files.locked(path(config)):
        data = read(config)
        kept, given = data.setdefault(thread.key_of(repo_name, number), {}), {str(one) for one in ids}
        owed = set(kept.pop("findings", None) or [])
        owed = owed - given if paid else owed | given
        if owed:
            kept["findings"] = sorted(owed)
        prwatch.write_json(path(config), data)


def press(config, repo_name, number, do, session, name=None):
    """Stop telling or Tell again on the card: (ok, message)."""
    if do not in PRESSES or not session:
        return False, "which session?"
    changes = {"stop": {"stopped": session, "owed": "stop"},
               "again": {"stopped": None, "owed": None, "told": None}}[do]
    change(config, repo_name, number, changes)
    name = name or "that session"
    if do == "stop":
        return True, PRESSES["stop"].format(name=name)
    told_again(config, repo_name, number)
    return True, (PRESSES["again"] if myprs.auto_fix_on(config, repo_name, number) else AGAIN_OFF).format(name=name)


def told_again(config, repo_name, number):
    """Tell it again: each item its session owes an answer starts its clock over (bin/answerclock.py), so the time it
    was stopped never counts."""
    owed = thread.owed(thread.of(config["state_dir"], repo_name, number))
    thread.told(config["state_dir"], repo_name, number, list(owed), prwatch.clock())


def card(config, repo_name, number, branch, sessions, others=(), waits=0, ticket=None, ended=None, claimed=None,
         rest=()):
    """The card's telling line: {state, number, branch, ticket, name, session, busy, since, asked, told, also, rest,
    ended, waits, others, claimed, refused, tmux}. claimed: {by: "session" | "card", at} when the session claimed the
    PR or you gave it, None when PR Watch picked it (the card says "picked by PR Watch"); refused: what it said when it
    said "not mine" (state "not mine": nothing goes to it, the card asks where the items go). sessions: the ticket's
    that run, its own first (bin/ticketsession.py: chosen()); ticket: the PR's story, None when it names none (one
    session per PR); ended: {name, at} while the ticket's own is gone, then none of `sessions` is told and the line
    asks which one is next (Tell another session: `also`, then `rest`). state: "off" (the PR's Auto-fix off: nothing by
    itself), "none" (no session on the ticket: "No session has claimed #N", `waits` open findings wait for one, none
    gone to you), "telling", "stopped" (Stop telling; also with Auto-fix off: a Send is refused too), "no messaging"
    (a Claude Code without it: the hook tells it at its next prompt), "not mine", "ended". also: the ticket's other
    sessions, which get nothing, each with its latest request for its hover (asked); others: your sessions in the repo
    on another branch (devsession.elsewhere()); rest: the rest of your running sessions, the most recent first
    (devsession.besides()), the same shape as also, no key when there are none. The card's selects offer also,
    others, then rest (Tell another session on every line drawn, also Auto-fix's starting line, which "none" becomes:
    bin/devstart.py; Send to another session, Give #N to it)."""
    tell, auto = of(config, repo_name, number), myprs.auto_fix_on(config, repo_name, number)
    shown = {"state": "off" if not auto else "none", "number": int(number), "branch": branch or "its branch",
             "ticket": ticket}
    rows = lambda some: [{"session": one["session"], "name": one["name"] or UNNAMED,   # noqa: E731
                          "busy": one["busy"], "since": one["since"], "asked": devsession.asked(one["session"])}
                         for one in some]
    shown.update({"rest": rows(rest)} if rest else {})   # "none" too: Auto-fix's starting line has the menu
    if ended:
        return dict(shown, state="ended", ended=ended, also=rows(sessions))
    if not sessions:
        return dict(shown, waits=waits, others=list(others)) if auto else shown
    target, told = sessions[0], tell.get("told") or {}
    shown.update(name=target["name"] or UNNAMED, session=target["session"], busy=target["busy"],
                 since=target["since"], asked=devsession.asked(target["session"]), also=rows(sessions[1:]),
                 told={key: told.get(key) for key in ("at", "what", "status", "notice", "name")}
                 if told.get("session") == target["session"] else None, claimed=claimed,
                 tmux=target.get("tmux") or "", refused=refused(tell, target["session"]), others=list(others))
    if shown["refused"]:
        shown["state"] = "not mine"
    elif stopped_for(tell, target["session"]):
        shown["state"] = "stopped"
    elif auto:
        shown["state"] = "telling" if target["messaging"] else "no messaging"
    return shown
