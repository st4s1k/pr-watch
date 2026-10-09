#!/usr/bin/python3
"""pr-watch's messenger: one message to one of your Claude sessions, through Claude Code's session messaging. One
short `claude -p` run sends it with a fixed prompt and prints SENT, HELD and Claude Code's notice (a message held for
an approval: the two sides run in different permission modes), or FAILED and why. It sends to the session's own socket
(`uds:<socket>`, of the newest process of its id: bin/health/), never to a name: a name ListAgents may not show,
or one two sessions share, reached the wrong one (the maintainer, 2026-10-08: "I don't see a robust communication
protocol between review and dev sessions"). A session with no process left is not sent to: "the session is gone",
the status "not reached"; any other trouble is "failed". It has SendMessage and nothing else (ToolSearch loads it when
deferred; no MCP server; safe mode: no CLAUDE.md, hooks or skills of yours); it runs in the state folder, never a
repo, and ends within SEND_LIMIT s: no session of pr-watch stays open for it. It tells your PR's session
(bin/devtell.py) and the session whose skill edit clashes with an update (bin/skilltalk.py).
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402

SEND_LIMIT = 120                                       # s a send may take
TOOLS = ("SendMessage", "ToolSearch")                  # all the messenger has
GONE = "the session is gone: no process of it runs"
UNREACHED = "not reached"                              # no process of the session runs: GONE
MISSED = ("failed", UNREACHED)                         # a message that did not go
PROMPT = ("You are pr-watch's messenger. Do only this. Send exactly the message between the two lines of dashes below, "
          "unchanged, with SendMessage to \"uds:{socket}\" (the Claude session {name}, session id {session}, folder "
          "{cwd}); use that address as it is, never a name. Load SendMessage with ToolSearch first when it is "
          "deferred. "
          "Then print one line and nothing else: SENT; or HELD and the delivery notice, when it says the message waits "
          "for an approval; or FAILED and why.\n"
          "-----\n{message}\n-----")


def marked(text, words):
    """(word, the rest of its line) of the last line of `text` that starts with one of `words` (markdown and quotes
    around it left out), or None: a run's verdict, a session's answer in a channel (bin/skilltalk.py)."""
    for line in reversed(text.splitlines()):
        said = line.strip().strip("*`>#- ")
        for word in words:
            if said.upper().startswith(word):
                return word, said[len(word):].strip(" :-—")
    return None


def verdict(done):
    """(status, notice) of the messenger's run: "sent", "held" with its notice, else "failed" with why."""
    found = marked(done.stdout or "", ("SENT", "HELD", "FAILED"))
    if found:
        return found[0].lower(), found[1]
    lines = [line.strip().strip("*`") for line in (done.stdout or "").splitlines() if line.strip()]
    return "failed", prwatch.one_line(done.stderr or (lines[-1] if lines else "") or f"exit {done.returncode}", 200)


def socket_of(target, found=None):
    """The socket of the newest process of the target's session id, or "" when none runs. found:
    health.sessions(), read when not given."""
    row = health.newest(target.get("session"), health.sessions() if found is None else found)
    return (row or {}).get("socket") or ""


def send(config, target, text, found=None):
    """The message to the session (target: {name, session, cwd}, e.g. a row of bin/ticketsession.py's chosen()), by
    one `claude -p` run to its socket: (status, notice)."""
    import background                                     # here: its import is heavy, and the hook needs none of it
    socket = socket_of(target, found)
    if not socket:
        return UNREACHED, GONE
    claude = background.tool("claude")
    if not claude:
        return "failed", "Claude Code is not installed"
    done = prwatch.outside([claude, "-p", PROMPT.format(socket=socket, name=target["name"] or "an unnamed session",
                                                        session=target["session"], cwd=target["cwd"], message=text),
                            "--tools", ",".join(TOOLS), "--allowedTools", *TOOLS, "--permission-mode", "dontAsk",
                            "--strict-mcp-config", "--safe-mode",
                            *reviews.model_flags(reviews.model_of(config, reviews.ANSWERING))], timeout=SEND_LIMIT,
                           cwd=config["state_dir"],
                           stdin=subprocess.DEVNULL)
    return verdict(done)
