#!/usr/bin/python3
"""pr-watch tells your PR's ticket's Claude session (bin/ticketsession.py) what the PR's threads have for it
(bin/thread/), through Claude Code's session messaging: with the PR's Auto-fix on (bin/myprs/), the open findings
when it is first found or when you turn it on, then each new review's result, a mark you set on the card and each answer
of the review (bin/threadcarry.py); off, only what you send from the card (Send to my session). Every message says how
to answer: one pr-watch command (bin/threadreply.py), which pr-watch types into the review's window. The message is
built here from fixed templates; the messenger sends it (core/messenger.py: one short `claude -p` run).

Which session is told is the PR's ticket's own (bin/ticketsession.py). Each PR's telling, <state_dir>/tell.json:
{"<repo>#<PR>": {stopped: the one you stopped telling (stopped_for(): nothing about the PR goes to it, by itself or by
a press, until you pick it again), owed: a line owed to it ("stop"), findings: the ids a Send press owes it, told:
{session, name, pid: the process it went to, at, what, status, notice, log, ids, pressed: it carried a Send press},
rebase: "<main head>@<PR head>:<state>:<why>" of the last rebase line (bin/rebasetell.py: a line alone asks
no answer),
refused: {session: {name, at, why, ids, word}}: the sessions that said "not mine" or let the PR go
(bin/answers.py, bin/claims.py): nothing more goes to them}}. A message sent that its session's log did not take
within DELIVERY s is "not delivered" (settle()). Every message says how to claim the PR and how to answer: ack,
not-mine or a reply; and, but to PR Watch's own fixer, which may not run them, how to mark the story as waiting for
someone outside GitHub: wait and unwait (bin/waitmark.py). The card's telling line and its presses: bin/tellcard.py.
"""
import json
import os
import shlex
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from myprs.api import findingwords  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
from core import files, messenger, paneinput  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from reviews import api as reviews  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
FILE = "tell.json"                                     # in the state folder
DELIVERY = 120                                         # s for a sent message to reach its session's log
TOOK = ("sent", "delivered", "held", "prompt", reviews.UNKNOWN)   # told: its hook's line is not needed
CTL = os.path.join(HERE, "pr-watch-ctl.sh")            # the reply command: pr-watch-ctl.sh reply …
UNNAMED = "an unnamed session"                         # a session Claude Code's list gives no name
FAILED = "Tell again on its My PRs card sends the open findings once more; Copy as prompt gives them as text."
HEAD = "pr-watch, {repo} #{pr} ({branch})"
ANSWER = ("Answer each finding with one command: {command} <id> \"<what you say>\" (several: f1,f3). pr-watch types "
          "it into the review's window and brings its answer here. A question, or \"fixed locally\", waits for the "
          "review's answer; \"noted\" asks nothing. A fix not pushed yet: say where it is, add --folder <your "
          "worktree> or --diff <file> (--diff -: from stdin, as in git diff --staged | … --diff -). The review reads "
          "only that; a reply that says fixed with neither names the folder it runs in. A diff never goes in the "
          "text: its card folds it to one line.")
FINDINGS = "findings"                                  # a message's topic (topics()) but a comment or a check
# a failing check's word (bin/checksession/checktell.py): kept under the check on the card, never typed into a review's window
CHECK_ANSWER = ("Say your word on each failing check with one command: {command} check:<name> \"<what you say>\", "
                "as \"noted, no change: not required\". It shows under the check on the My PRs card and goes to no "
                "review: none answers a check. A fix for a check: stage it (git add), then {ends}")
PROTOCOL = ("Answer this message within 10 minutes, one command: {ack} (taking it), {not_mine} \"<why>\" (not your "
            "PR: PR Watch asks the person where it goes and tells you nothing more about it) or a reply. No answer: "
            "one reminder at 10 minutes, and at 20 the card turns red. With the PR's Auto-fix on, PR Watch's own "
            "session takes the PR from a session of the person's at 10 minutes instead. {claim} makes this PR yours, "
            "so PR Watch tells you and only you; {unclaim} lets it go.")
# the protocol's end for a session of yours: PR Watch's own fixer runs wait and unwait too (bin/fixtools.py
# CTL_WORDS), but its pr-fix skill tells it so, so a message to it leaves this out
WAITS = (" When the work waits for an answer from someone outside GitHub (on Slack, in Jira), {wait} \"<who>\" "
         "\"<what>\" [--link <url>] holds this PR and the PRs stacked on it (add --story for every PR of the story): "
         "Merge holds them until {unwait}.")
STOP = "{head}: pr-watch stops telling you about this PR (Stop telling on its My PRs card; Tell again there resumes)."
REPORTED = "{ticket} review of #{pr} reported: {text} (record {id})"   # a private review's report (bin/reporttell.py)
COMMENT = "{label} · {place}{outdated} · {what} · {url}\n{text}"
NO_LINE = "on no line of the diff"                   # COMMENT's what: a comment in the conversation, a review's text
TEAMMATE = ("A message \"on GitHub\" is a teammate's comment on the PR, not one of the review's findings: do what it "
            "asks in this checkout, run the repo's tests and stage what you changed (git add); {ends} Then say what "
            "you did with each comment, one command each: {command} <c-id> fixed|\"your call\"|\"not changed\" "
            "\"<why, one line>\" [--reply \"<your reply to the teammate>\"]. fixed: changed and staged; say where it "
            "is with --folder <your worktree> or --diff <file> (with neither: the folder the command runs in), the "
            "only place the review reads; your call: only your user can decide it (say why); not changed: say why. A "
            "--reply shows under the comment on the My PRs card, with Post, until a reply of yours is on GitHub. "
            "{threads}{post}")
# a comment that came after the PR merged (API-5121, 2026-10-29): ask your user first, change nothing
AFTER_MERGE = ("\n{branch} is merged: this comment came after the merge. Inside the ticket: change nothing, ask for no "
               "ticket and reply in no thread yet; run `$CTL question <KEY>` naming the comments, with the choices "
               "\"New PR on <KEY>\" and \"New ticket\". Outside the ticket: `$CTL ticket-needed`, no question.")
# a change the ticket's session handed you (bin/handed/): what to do with it and the command that says it is done
HANDED = ("A message that \"hands you a change\" comes from the ticket's session through PR Watch, not from the review: "
          "make the change in this checkout, run the repo's tests and stage it (git add); {ends} Then say it is done, "
          "one command each: {command} <h-id> \"<what you did, one line>\" [--folder <your worktree> | --diff "
          "<file>]: the review reads it there, and it shows as done on the My PRs card.")
# the replies you drafted; True: the PR's Auto-push on, PR Watch posts a fix's right after its own push
POSTS = {False: "",
         True: " PR Watch posts the replies you drafted to the comments it fixed once its push is made."}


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
    return reached(of(config, repo_name, number), session)


def reached(tell, session):
    """told_it() of the PR's telling `tell` (of()'s)."""
    told = tell.get("told") or {}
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


def change_command(repo_name, number):
    """The fix session's word that a handed change is done, as it runs it: `<pr-watch-ctl.sh> change-done <repo> <pr>`,
    then the change's id and what it did (bin/handchange.py)."""
    return ctl("change-done", repo_name, number)


def comment_command(repo_name, number):
    """Your session's word on a teammate's comment, as it runs it: `<pr-watch-ctl.sh> comment <repo> <pr>`, then the
    comment's label, the word and why (bin/commentreport.py)."""
    return ctl("comment", repo_name, number)


def answer(repo_name, number, fixer=False):
    """How to answer: per finding, then the protocol's ack, not-mine and claim (protocol())."""
    return ANSWER.format(command=command(repo_name, number)) + "\n\n" + protocol(repo_name, number, fixer)


def protocol(repo_name, number, fixer=False):
    """The protocol: ack, not-mine or a reply, claim and unclaim; then wait and unwait (bin/waitmark.py), but for
    PR Watch's own fixer (`fixer`: bin/devcheckouts.py is_fixer()), whose pr-fix skill tells it."""
    said = PROTOCOL.format(ack=ctl("ack", repo_name, number), not_mine=ctl("not-mine", repo_name, number),
                           claim=ctl("claim", repo_name, number), unclaim=ctl("unclaim", repo_name, number)) \
        + fixpush.staged(ctl("fixes-staged", repo_name, number))
    return said if fixer else said + WAITS.format(wait=ctl("wait", repo_name, number),
                                                  unwait=ctl("unwait", repo_name, number))


def opening(sentence, intro):
    """A message's first line, then the lines a session told the first time reads under it (bin/devintro.py)."""
    return sentence + (f"\n{intro}" if intro else "")


def first(repo_name, number, review, branch, auto, ids=None, push=False, intro="", fixer=False):
    """The open findings (ids: those alone, sent from the card), for a session told the first time; push: it pushes
    the settled fixes itself (findingwords.ask()); intro: why the PR is its own and where to fix it (opening());
    fixer: it is PR Watch's own fixer (protocol())."""
    findings = [item for item in findingwords.open_findings(review) if ids is None or str(item.get("id")) in ids]
    count = ("" if ids is None else "sent from its My PRs card, ") + \
        f"{len(findings)} {'open ' if ids is None else ''}finding{'' if len(findings) == 1 else 's'}"
    return (opening(f"{head(repo_name, number, branch)}: {count} of the private review at "
                    f"{str(review.get('head') or '')[:7]}.", intro)
            + f"\n\n{findingwords.by_id(findings)}\n\n{findingwords.ask(auto, push)}\n\n"
            + answer(repo_name, number, fixer))


def message_text(message):
    """One message of a thread as a session reads it: "review (f1): …", then the diff it came with."""
    ids, diff = message.get("ids") or [], message.get("diff")
    about = f" ({', '.join(ids)})" if ids else ""
    return (f"{message.get('who') or message.get('from')}{about}: {message['text']}"
            + (f"\n\nIts diff:\n```diff\n{diff}\n```" if diff else ""))


KIND_TOPICS = {thread.COMMENT: {thread.COMMENT}, thread.CHECK: {thread.CHECK},   # a kind about itself, whatever its ids
               thread.CHANGE: {thread.CHANGE}, thread.REBASE: set(), thread.CLEAR: set()}   # a rebase or its skip, a clean review: nothing to answer


def topics(message):
    """What a message of the threads is about, so its end says how to answer it: a teammate's comment, failing checks
    (told, or "check:<name>" ids), the findings (any other id, or none), both of the last two (a reminder about f1
    and check:test), or nothing (a rebase line)."""
    if message.get("kind") in KIND_TOPICS:
        return set(KIND_TOPICS[message["kind"]])
    return {thread.CHECK if thread.is_check(one) else FINDINGS for one in message.get("ids") or []} or {FINDINGS}


def carried(repo_name, number, branch, messages, auto, push=False, intro="", fixer=False):
    """The threads' messages to your side: the review's answers, a review's result, a mark set on the card, a debate
    gone to the person or their pick (alone with Auto-fix off: no "change nothing" line, the pick is their say),
    Auto-push's word (with it: no finding's line, it says itself to push now), a teammate's comment on GitHub (what to
    do with it and the command that says what was done; only those: no finding's line, no reply command), a failing
    check (its own word, CHECK_ANSWER; only those: no finding's line either). Each ends with the protocol (fixer: to
    PR Watch's own fixer, protocol()). intro: for a session not told about the PR before (opening())."""
    kinds, about = {one.get("kind") for one in messages}, set().union(*(topics(one) for one in messages))
    if not about:                                       # pr-watch's lines that ask nothing alone: one line, no answer
        return opening(f"{head(repo_name, number, branch)}: " + "; ".join(one["text"] for one in messages), intro)
    alone = thread.PUSH in kinds or not auto and kinds == {thread.SETTLE}
    findings = FINDINGS in about
    teammate = [TEAMMATE.format(command=comment_command(repo_name, number), ends=findingwords.ENDS[push],
                                threads=fixpush.THREADS, post=POSTS[push])] if thread.COMMENT in about else []
    checks = [CHECK_ANSWER.format(command=command(repo_name, number), ends=findingwords.ENDS[push])] \
        if thread.CHECK in about else []
    handed = [HANDED.format(command=change_command(repo_name, number), ends=findingwords.ENDS[push])] \
        if thread.CHANGE in about else []
    ends = ([findingwords.ask(auto, push)] if findings and not alone else []) + teammate + handed \
        + ([ANSWER.format(command=command(repo_name, number))] if findings else []) + checks \
        + [protocol(repo_name, number, fixer)]
    return (opening(f"{head(repo_name, number, branch)}: {len(messages)} new message{'' if len(messages) == 1 else 's'}"
                    " for you.", intro) + "\n\n" + "\n\n".join([message_text(one) for one in messages] + ends))


def comment(found, gone=None):
    """A teammate's comment (bin/teamcomments/ told.untold()) as a message of its thread: (who, text): "<login> on
    GitHub", and its label (c<id>: your session's word names it), where, whether it opens a thread (or is on no line:
    in the conversation, in a review), its URL, then what it says. gone: closedpr.state()'s, a merged PR says so."""
    after = AFTER_MERGE.format(branch=gone.get("branch") or "The PR") if (gone or {}).get("word") == "merged" else ""
    return f"{found.get('by') or 'someone'} on GitHub", COMMENT.format(
        label=found.get("label") or "", place=teamcomments.place(found),
        outdated=" (outdated)" if found.get("outdated") else "", url=found.get("url") or "",
        what=NO_LINE if found.get("kind") else "a new thread" if found.get("opens") else "a reply in its thread",
        text=found.get("text") or "") + after


def stopped(repo_name, number, branch):
    return STOP.format(head=head(repo_name, number, branch))


def reported(ticket, number, text, record_id):
    """A private review's report (pr-watch-ctl.sh report) as one line, told to its story's session."""
    return REPORTED.format(ticket=ticket, pr=int(number), text=str(text).strip(), id=record_id)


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
    itself or by a Send, until you pick it again (Tell again, or picked back in the name's menu)."""
    return bool(session) and tell.get("stopped") == session


def refused(tell, session):
    """What the session said when it refused the PR ({name, at, why, ids, word}), or None."""
    return (tell.get("refused") or {}).get(session) if session else None


# ---------- the send ----------

def size(session):
    return paneinput.size(health.transcript(session))


def remember(config, repo_name, number, target, now, what, status, notice=None, log=None, ids=(), pressed=False,
             mark=None):
    """What was told, on the card: the findings it carried (`ids`) wait for an answer. pressed: it carried a Send press
    (owed again if it missed). mark: what the message carried, settle() reads the session's log for it."""
    change(config, repo_name, number, {"told": {"session": target["session"], "name": target["name"],
                                                "pid": target.get("pid"), "at": now.strftime(prwatch.STAMP),
                                                "what": what, "status": status, "notice": notice or None, "log": log,
                                                "ids": list(ids) or None, "pressed": pressed or None, "mark": mark}})
    if status in TOOK:
        thread.told(config["state_dir"], repo_name, number, ids, now)


def record_told(config, repo_name, number, target, now, what, status, notice, log, ids=(), pressed=False, mark=None):
    """What was told (remember()), and in Errors (report_told()): the door (bin/reviews/tell.py) wrote its line."""
    remember(config, repo_name, number, target, now, what, status, notice, log, ids, pressed, mark)
    report_told(config, repo_name, number, target["name"], what, status, notice, logged=False)


def report_told(config, repo_name, number, name, what, status, notice, failed=FAILED, group="tell", logged=True):
    """A message to a session, in actions.log (unless `logged` is False: the door wrote it): a held one is an info in
    Errors (Claude Code's rule), a failed one a warning whose fix hint is `failed`; one record per PR and `group`."""
    name = name or "the session"
    if logged:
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


def arrived(told):
    """True when the session's log holds the message `told` records: its mark, else (an older record) it grew since."""
    if told.get("mark"):
        return reviews.arrived(health.transcript(told["session"]), told["mark"])
    return (size(told["session"]) or 0) > told["log"]


def settle(config, now):
    """A message sent DELIVERY s ago (sent, or unknown: no answer in time): "delivered" once its session's log holds
    it, else "not delivered" (the findings it told wait for no answer: Send is back for them)."""
    due = lambda told: told.get("status") in ("sent", reviews.UNKNOWN) \
        and (told.get("mark") or told.get("log") is not None) \
        and now >= prwatch.parse_stamp(told["at"]) + timedelta(seconds=DELIVERY)   # noqa: E731
    if not any(due(tell.get("told") or {}) for tell in read(config).values()):
        return
    lost = []
    with files.locked(path(config)):                      # a run may tell meanwhile: only the record read here moves
        data = read(config)
        for key, tell in data.items():
            told = tell.get("told") or {}
            if due(told):
                told["status"] = "delivered" if arrived(told) else "not delivered"
                lost += [(key, told.get("ids") or [])] if told["status"] == "not delivered" else []
        prwatch.write_json(path(config), data)
    for key, ids in lost:
        thread.untold(config["state_dir"], *thread.pr_of(key), ids)
