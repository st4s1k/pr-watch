#!/usr/bin/python3
"""pr-watch tells your PR's ticket's Claude session (bin/ticketsession.py) what the PR's threads have for it
(bin/thread/), through Claude Code's session messaging: with the PR's Auto-fix on (bin/autofix.py), the open findings
when it is first found or when you turn it on, then each new review's result, a mark you set on the card and each answer
of the review (bin/threadcarry.py); off, only what you send from the card (Send to my session). Every message says how
to answer: one pr-watch command (bin/threadreply.py), which pr-watch types into the review's window. The message is
built here from fixed templates; one short `claude -p` run sends it with a fixed prompt and prints SENT, HELD and Claude
Code's notice (a message held for an approval: the two sides run in different permission modes), or FAILED and why.
It has SendMessage and ListAgents and nothing else (ToolSearch loads them when deferred; no MCP server; safe mode: no
CLAUDE.md, hooks or skills of yours); it runs in the state folder, never a repo, and ends within SEND_LIMIT s: no
session of pr-watch stays open for it.

Which session is told is the PR's ticket's own (bin/ticketsession.py). Each PR's telling, <state_dir>/tell.json:
{"<repo>#<PR>": {stopped: the one you stopped telling, owed: a line owed to it ("stop"), findings: the ids a Send press
owes it, told: {session, name, at, what, status, notice, log}}}. A message sent that its session's log did not take
within DELIVERY s is "not delivered" (settle()).
"""
import json
import os
import shlex
import subprocess
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import autofix  # noqa: E402
import devsession  # noqa: E402
import findingwords  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402
import reviewmodels  # noqa: E402
from core import files  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
FILE = "tell.json"                                     # in the state folder
SEND_LIMIT = 120                                       # s a send may take
DELIVERY = 120                                         # s for a sent message to reach its session's log
TOOK = ("sent", "delivered", "held", "prompt")         # told: its hook's line is not needed
TOOLS = ("SendMessage", "ListAgents", "ToolSearch")    # all the messenger has
CTL = os.path.join(HERE, "pr-watch-ctl.sh")            # the reply command: pr-watch-ctl.sh reply …
HEAD = "pr-watch, {repo} #{pr} ({branch})"
ANSWER = ("Answer each finding with one command: {command} <id> \"<what you say>\" (several: f1,f3). pr-watch types "
          "it into the review's window and brings its answer here. A question, or \"fixed locally\", waits for the "
          "review's answer; \"noted\" asks nothing. A diff never goes in the text: add --diff <file> (--diff -: "
          "from stdin, as in git diff --staged | … --diff -); its card folds it to one line.")
STOP = "{head}: pr-watch stops telling you about this PR (Stop telling on its My PRs card; Tell again there resumes)."
COMMENT = "{label} · {place}{outdated} · {what} · {url}\n{text}"
TEAMMATE = ("A message \"on GitHub\" is a teammate's comment on the PR, not one of the review's findings: do what it "
            "asks in this checkout, run the repo's tests and stage what you changed (git add); {ends} Then say what "
            "you did with each comment, one command each: {command} <c-id> fixed|\"your call\"|\"not changed\" "
            "\"<why, one line>\" --reply \"<your reply to the teammate>\". fixed: changed and staged; your call: only "
            "your user can decide it (say why); not changed: say why. The reply is a draft: {post}")
# who posts the reply; True: the PR's Auto-push on, a fix's reply goes up after your session's push
POSTS = {False: "your user posts it with one click on the My PRs card. Never answer or resolve the comment on GitHub "
                "yourself.",
         True: "once your push is seen, pr-watch tells you to post the replies of the comments it fixed; any other "
               "waits for your user's click on the My PRs card. Never resolve the comment on GitHub."}
PROMPT = ("You are pr-watch's messenger. Do only this. Send exactly the message between the two lines of dashes below, "
          "unchanged, with SendMessage to the Claude session named \"{name}\" (session id {session}, folder {cwd}); if "
          "ListAgents shows several rows with that name, take the one in that folder, with its [ref]. Load SendMessage "
          "and ListAgents with ToolSearch first when they are deferred. Then print one line and nothing else: SENT; or "
          "HELD and the delivery notice, when it says the message waits for an approval; or FAILED and why.\n"
          "-----\n{message}\n-----")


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
    return ANSWER.format(command=command(repo_name, number))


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
    gone to the person or their pick (these alone, with Auto-fix off: no "change nothing" line, the pick is their
    say), a teammate's comment on GitHub (what to do with it and the command that says what was done; only those: no
    finding's line, no reply command)."""
    comments = sum(one.get("kind") == thread.COMMENT for one in messages)
    only_comments = comments == len(messages)
    alone = not auto and all(one.get("kind") == thread.SETTLE for one in messages)
    teammate = [TEAMMATE.format(command=comment_command(repo_name, number), ends=findingwords.ENDS[push],
                                post=POSTS[push])] if comments else []
    ends = ([] if alone or only_comments else [findingwords.ask(auto, push)]) + teammate \
        + ([] if only_comments else [answer(repo_name, number)])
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


# ---------- the send ----------

def verdict(done):
    """(status, notice) of the messenger's run: "sent", "held" with its notice, else "failed" with why."""
    lines = [line.strip().strip("*`") for line in (done.stdout or "").splitlines() if line.strip()]
    for line in reversed(lines):
        for word in ("SENT", "HELD", "FAILED"):
            if line.upper().startswith(word):
                return word.lower(), line[len(word):].strip(" :-—")
    return "failed", prwatch.one_line(done.stderr or (lines[-1] if lines else "") or f"exit {done.returncode}", 200)


def send(config, target, text):
    """The message to the session (target: a row of bin/ticketsession.py's chosen()), by one `claude -p` run:
    (status, notice)."""
    import background                                     # here: its import is heavy, and the hook needs none of it
    claude = background.tool("claude")
    if not claude:
        return "failed", "Claude Code is not installed"
    done = prwatch.outside([claude, "-p", PROMPT.format(name=target["name"], session=target["session"],
                                                        cwd=target["cwd"], message=text),
                            "--tools", ",".join(TOOLS), "--allowedTools", *TOOLS, "--permission-mode", "dontAsk",
                            "--strict-mcp-config", "--safe-mode",
                            *reviewmodels.flags(reviewmodels.of(config, reviewmodels.ANSWERS))], timeout=SEND_LIMIT,
                           cwd=config["state_dir"],
                           stdin=subprocess.DEVNULL)
    return verdict(done)


def size(session):
    path_of = presence.transcript(session)
    try:
        return os.path.getsize(path_of) if path_of else None
    except OSError:
        return None


def remember(config, repo_name, number, target, now, what, status, notice=None, log=None, ids=()):
    """What was told, on the card: the findings it carried (`ids`) wait for an answer, and its folder, a clone of the
    PR's repo, is where the review may read your fixes."""
    change(config, repo_name, number, {"told": {"session": target["session"], "name": target["name"],
                                                "at": now.strftime(prwatch.STAMP), "what": what, "status": status,
                                                "notice": notice or None, "log": log, "ids": list(ids) or None}})
    if status in TOOK:
        thread.told(config["state_dir"], repo_name, number, ids, now)
        if target.get("cwd") and target.get("repo", repo_name) == repo_name:   # a ticket's PRs span repos
            thread.seen_in(config["state_dir"], repo_name, number, target["cwd"])


def record_told(config, repo_name, number, target, now, what, status, notice, log, ids=()):
    """What was told (remember()), in actions.log: a held one is an info in Errors (Claude Code's rule), a failed one
    a warning."""
    name = target["name"] or "the session"
    remember(config, repo_name, number, target, now, what, status, notice, log, ids)
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: told {name} ({what}) through Claude Code's "
                                            f"messaging: {status}" + (f": {notice}" if notice else ""))
    group = f"tell {repo_name}#{int(number)}"
    if status == "held":
        prwatch.report(SOURCE, "info", f"{repo_name} #{number}: pr-watch's message to {name} waits for your approval "
                       "there", fix_hint="Approve it in that session: Claude Code holds a message between sessions in "
                       "different permission modes. The next message still goes.", state_dir=config["state_dir"],
                       repo=repo_name, group=group)
    elif status == "failed":
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: pr-watch could not tell {name}: {notice}",
                       fix_hint="Tell again on its My PRs card sends the open findings once more; Copy as prompt "
                       "gives them as text.", state_dir=config["state_dir"], repo=repo_name, group=group)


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
    return True, PRESSES[do].format(name=name or "that session")


def card(config, repo_name, number, branch, sessions, others=(), waits=0, ticket=None, ended=None):
    """The card's telling line: {state, branch, ticket, name, session, busy, since, asked, told, also, ended, waits,
    others}. sessions: the ticket's that run, its own first (bin/ticketsession.py: chosen()); ticket: the PR's story,
    None when it names none (one session per PR); ended: {name, at} while the ticket's own is gone, then none of
    `sessions` is told and the line asks which one is next ("Tell another session…": `also`). state: "off" (the PR's
    Auto-fix off: nothing by itself), "none" (no session on the ticket: the note next to Auto-fix says that `waits`
    open findings wait for one, none gone to you, and names `others`, the sessions in the repo on another branch:
    devsession.elsewhere()), "telling", "stopped" (Stop telling), "no messaging" (a Claude Code without it: the hook
    tells it at its next prompt), "ended". also: the ticket's other sessions, which get nothing, each with its latest
    request for its hover (asked)."""
    tell, auto = of(config, repo_name, number), autofix.active(config, repo_name, number)
    shown = {"state": "off" if not auto else "none", "branch": branch or "its branch", "ticket": ticket}
    rows = lambda some: [{"session": one["session"], "name": one["name"] or "an unnamed session",   # noqa: E731
                          "busy": one["busy"], "since": one["since"], "asked": devsession.asked(one["session"])}
                         for one in some]
    if ended:
        return dict(shown, state="ended", ended=ended, also=rows(sessions))
    if not sessions:
        return dict(shown, waits=waits, others=list(others)) if auto else shown
    target, told = sessions[0], tell.get("told") or {}
    shown.update(name=target["name"] or "an unnamed session", session=target["session"], busy=target["busy"],
                 since=target["since"], asked=devsession.asked(target["session"]), also=rows(sessions[1:]),
                 told={key: told.get(key) for key in ("at", "what", "status", "notice")}
                 if told.get("session") == target["session"] else None)
    if auto:
        shown["state"] = "stopped" if tell.get("stopped") == target["session"] \
            else "telling" if target["messaging"] else "no messaging"
    return shown
