#!/usr/bin/python3
"""pr-watch tells the Claude session on your PR's branch (bin/devsession.py) what its channel has for it, through
Claude Code's session messaging: with the PR's Auto-fix on (bin/autofix.py), the open findings when it is first
found or when you turn it on, then each new message the review or pr-watch writes to your side (bin/channelcarry.py);
off, only what you send from the card. The
message is built here from fixed templates; one short `claude -p` run sends it with a fixed prompt and prints SENT,
HELD and Claude Code's notice (a message held for an approval: the two sides run in different permission modes), or
FAILED and why. It has SendMessage and ListAgents and nothing else (ToolSearch loads them when deferred; no MCP
server; safe mode: no CLAUDE.md, hooks or skills of yours); it runs in the state folder, never a repo, and ends
within SEND_LIMIT s: no session of pr-watch stays open for it.

Each PR's telling, <state_dir>/channels/tell.json: {"<repo>#<PR>": {pick: the session picked on the card, stopped:
the one you stopped telling, owed: a line owed to it ("stop"), findings: the ids a Send press owes it, told:
{session, name, at, what, status, notice, log}}}. A message sent that its session's log did not take within
DELIVERY s is "not delivered" (settle()).
"""
import json
import os
import subprocess
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import autofix  # noqa: E402
import channel  # noqa: E402
import channelfile  # noqa: E402
import channelwords  # noqa: E402
import devsession  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402
import reviewmodels  # noqa: E402

SOURCE = "channels"                                    # in the Errors panel
FILE = "tell.json"                                     # in the channels folder
SEND_LIMIT = 120                                       # s a send may take
DELIVERY = 120                                         # s for a sent message to reach its session's log
TOOK = ("sent", "delivered", "held", "prompt")         # told: its hook's line is not needed
TOOLS = ("SendMessage", "ListAgents", "ToolSearch")    # all the messenger has
HEAD = "pr-watch, {repo} #{pr} ({branch}), channel {name}"
ANSWER = ("Answer in the channel file {file}: append `### [<YYYY-MM-DD HH:MM>] {alias} → review: <what>` with your text "
          "under it (the open-channel skill's format), each finding by its id. No watch: pr-watch brings each new "
          "message here, and types yours into the review's window.")
CLOSED = "The channel is closed: nothing to answer, and no ack is needed."
STOP = "{head}: pr-watch stops telling you about this PR (Stop telling on its My PRs card; Tell again there resumes)."
PROMPT = ("You are pr-watch's messenger. Do only this. Send exactly the message between the two lines of dashes below, "
          "unchanged, with SendMessage to the Claude session named \"{name}\" (session id {session}, folder {cwd}); if "
          "ListAgents shows several rows with that name, take the one in that folder, with its [ref]. Load SendMessage "
          "and ListAgents with ToolSearch first when they are deferred. Then print one line and nothing else: SENT; or "
          "HELD and the delivery notice, when it says the message waits for an approval; or FAILED and why.\n"
          "-----\n{message}\n-----")


def path(config):
    return os.path.join(channel.folder(config), FILE)


def read(config):
    try:
        with open(path(config)) as source:
            data = json.load(source)
        return {key: value for key, value in data.items() if isinstance(value, dict)} if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def of(config, repo_name, number):
    return read(config).get(channel.key_of(repo_name, number)) or {}


def change(config, repo_name, number, changes):
    """One PR's telling updated with `changes` (None removes a field), under the channels' lock."""
    with channel.locked(config):
        data = read(config)
        kept = data.setdefault(channel.key_of(repo_name, number), {})
        kept.update(changes)
        data[channel.key_of(repo_name, number)] = {key: value for key, value in kept.items() if value is not None}
        prwatch.write_json(path(config), data)


def told_it(config, repo_name, number, session):
    """True when pr-watch told this session about the PR's channel (a message it took, or held for its approval)."""
    told = of(config, repo_name, number).get("told") or {}
    return told.get("session") == session and told.get("status") in TOOK


def heard(config, repo_name, number, session, now):
    """The hook told this session at its prompt, the first told about this PR: pr-watch carries the next messages to
    it, not the findings again."""
    if not of(config, repo_name, number).get("told"):
        change(config, repo_name, number, {"told": {"session": session, "at": channel.stamp(now),
                                                    "what": "at its prompt", "status": "prompt"}})


# ---------- the words ----------

def head(record, branch):
    return HEAD.format(repo=record["repo"], pr=record["pr"], branch=branch or "its branch", name=record["name"])


def answer(record):
    return ANSWER.format(file=record["file"], alias=record["repo"])


def first(record, review, branch, auto, ids=None):
    """The open findings (ids: those alone, sent from the card), for a session told the first time."""
    findings = [item for item in channelwords.open_findings(review) if ids is None or str(item.get("id")) in ids]
    count = ("" if ids is None else "sent from its My PRs card, ") + \
        f"{len(findings)} {'open ' if ids is None else ''}finding{'' if len(findings) == 1 else 's'}"
    return (f"{head(record, branch)}: {count} of the private review at {str(review.get('head') or '')[:7]}.\n\n"
            f"{channelwords.by_id(findings)}\n\n{channelwords.ASK[auto]}\n\n{answer(record)}")


def carried(record, branch, messages, auto):
    """Messages of the channel to your side, each as the file has it."""
    closed = channelfile.word(messages[-1][2]) == "close"
    return (f"{head(record, branch)}: {len(messages)} new message{'' if len(messages) == 1 else 's'} for you.\n\n"
            f"{channelwords.as_text(messages)}\n\n" + (CLOSED if closed else f"{channelwords.ASK[auto]}\n\n{answer(record)}"))


def stopped(record, branch):
    return STOP.format(head=head(record, branch))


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
    """The message to the session (target: devsession.on_branch()'s), by one `claude -p` run: (status, notice)."""
    import background                                     # here: its import is heavy, and the hook needs none of it
    claude = background.tool("claude")
    if not claude:
        return "failed", "Claude Code is not installed"
    done = prwatch.outside([claude, "-p", PROMPT.format(name=target["name"], session=target["session"],
                                                        cwd=target["cwd"], message=text),
                            "--tools", ",".join(TOOLS), "--allowedTools", *TOOLS, "--permission-mode", "dontAsk",
                            "--strict-mcp-config", "--safe-mode",
                            *reviewmodels.flags(reviewmodels.of(config, "channel"))], timeout=SEND_LIMIT,
                           cwd=config["state_dir"],
                           stdin=subprocess.DEVNULL)
    return verdict(done)


def size(session):
    path_of = presence.transcript(session)
    try:
        return os.path.getsize(path_of) if path_of else None
    except OSError:
        return None


def record_told(config, record, target, now, what, status, notice, log):
    """What was told, on the card; a held one is an info in Errors (Claude Code's rule), a failed one a warning."""
    repo_name, number, name = record["repo"], record["pr"], target["name"] or "the session"
    change(config, repo_name, number, {"told": {"session": target["session"], "name": target["name"],
                                                "at": channel.stamp(now), "what": what, "status": status,
                                                "notice": notice or None, "log": log}})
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
    """A message sent DELIVERY s ago: "delivered" once its session's log grew since, else "not delivered"."""
    due = lambda told: told.get("status") == "sent" and told.get("log") is not None \
        and now >= prwatch.parse_stamp(told["at"]) + timedelta(seconds=DELIVERY)   # noqa: E731
    if not any(due(tell.get("told") or {}) for tell in read(config).values()):
        return
    with channel.locked(config):                          # a run may tell meanwhile: only the record read here moves
        data = read(config)
        for tell in data.values():
            told = tell.get("told") or {}
            if due(told):
                told["status"] = "delivered" if (size(told["session"]) or 0) > told["log"] else "not delivered"
        prwatch.write_json(path(config), data)


# ---------- the card ----------

PRESSES = {"pick": "{name} is the session told from now on",
           "stop": "Stopped telling {name}: nothing more about this PR goes to it",
           "again": "Telling {name} again: the open findings go first"}


def owe(config, repo_name, number, ids, paid=False):
    """A Send press on the card: these findings go to the session on the branch (also with Auto-fix off); paid: they
    went (or nobody is there to take them), and leave the list (a press meanwhile keeps its own)."""
    with channel.locked(config):
        data = read(config)
        kept, given = data.setdefault(channel.key_of(repo_name, number), {}), {str(one) for one in ids}
        owed = set(kept.pop("findings", None) or [])
        owed = owed - given if paid else owed | given
        if owed:
            kept["findings"] = sorted(owed)
        prwatch.write_json(path(config), data)


def press(config, repo_name, number, do, session, name=None):
    """A session picked on the channel box, Stop telling, or Tell again: (ok, message)."""
    if do not in PRESSES or not session:
        return False, "which session?"
    changes = {"pick": {"pick": session, "stopped": None, "owed": None},
               "stop": {"stopped": session, "owed": "stop"},
               "again": {"stopped": None, "owed": None, "told": None}}[do]
    change(config, repo_name, number, changes)
    return True, PRESSES[do].format(name=name or "that session")


def card(config, repo_name, number, branch, sessions):
    """The channel box's telling: {state, branch, name, session, busy, since, told, sessions}. state: "off" (the PR's
    Auto-fix off: nothing by itself), "none" (no session on the branch), "telling", "stopped" (Stop telling), "no messaging" (a
    Claude Code without it: the hook tells it at its next prompt). sessions: the picker's rows, each with its latest
    request, only when several are on the branch (sessions: devsession.on_branch(); ordered as the run orders them)."""
    tell, auto = of(config, repo_name, number), autofix.active(config, repo_name, number)
    sessions = devsession.ordered(sessions, tell.get("pick"), (tell.get("told") or {}).get("session"))
    shown = {"state": "off" if not auto else "none", "branch": branch or "its branch"}
    if not sessions:
        return shown
    target, told = sessions[0], tell.get("told") or {}
    shown.update(name=target["name"] or "an unnamed session", session=target["session"], busy=target["busy"],
                 since=target["since"], told={key: told.get(key) for key in ("at", "what", "status", "notice")}
                 if told.get("session") == target["session"] else None)
    if auto:
        shown["state"] = "stopped" if tell.get("stopped") == target["session"] \
            else "telling" if target["messaging"] else "no messaging"
    if len(sessions) > 1:
        shown["sessions"] = [{"session": one["session"], "name": one["name"] or "an unnamed session",
                              "busy": one["busy"], "since": one["since"], "asked": devsession.asked(one["session"])}
                             for one in sessions]
    return shown
