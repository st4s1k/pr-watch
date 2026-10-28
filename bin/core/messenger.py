"""pr-watch's messenger: one message to one of your Claude sessions, through Claude Code's session messaging. One
short `claude -p` run sends it with a fixed prompt and prints SENT, HELD and Claude Code's notice (a message held for
an approval: the two sides run in different permission modes), or FAILED and why. It sends to the session's own socket
(`uds:<socket>`, of the newest process of its id), in the told session's permission mode when PR Watch started it
(core/ownmodes.py: then Claude Code holds nothing), else in don't-ask (MODE), never to a name: a name ListAgents may not show,
or one two sessions share, reached the wrong one (the maintainer, 2026-10-08: "I don't see a robust communication
protocol between review and dev sessions"). A session with no process left is not sent to: "the session is gone",
the status "not reached"; any other trouble is "failed". It has SendMessage and nothing else (ToolSearch loads it when
deferred; no MCP server; safe mode: no CLAUDE.md, hooks or skills of yours); it runs in the state folder, never a
repo, and ends within SEND_LIMIT s: no session of pr-watch stays open for it. It tells your PR's session
(bin/devtell.py) and the session whose skill edit clashes with an update (bin/skilltalk.py), both through the door
(bin/reviews/tell.py). What it reads of the top comes in as arguments: Claude Code's session list (bin/health/'s api)
and the model's flags (the reviews' answering model): `reviews.messages.send` wires both. Each run is named by the key it
carries to, "PR Watch · to ABC-121" (name_of()), so ListAgents and the dev board say what it is (the maintainer,
2026-10-16: "name sessions something explicit").
"""
from __future__ import annotations

import re
import subprocess
import sys
from typing import Any, Dict, Iterable, List, Optional, Protocol, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import commands, log, tools  # noqa: E402

SEND_LIMIT = 120                                       # s a send may take
TOOLS = ("SendMessage", "ToolSearch")                  # all the messenger has
MODE = "dontAsk"                                       # its permission mode, to a session of yours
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
Session = Dict[str, Any]                               # one row of Claude Code's session list
NAME = "PR Watch · to {to}"                            # its run's name
KEY = re.compile(r"(?<![A-Za-z0-9])[A-Z][A-Z0-9_]+-\d+(?![A-Za-z0-9])")   # a Jira key, as bin/cards/ticketkey.py's


class Sessions(Protocol):
    """What the messenger reads of Claude Code's session list (bin/health/'s api)."""

    def sessions(self) -> Optional[List[Session]]: ...

    def newest(self, session: Optional[str], found: Optional[Iterable[Session]]) -> Optional[Session]: ...


def marked(text: str, words: Sequence[str]) -> Optional[Tuple[str, str]]:
    """(word, the rest of its line) of the last line of `text` that starts with one of `words` (markdown and quotes
    around it left out), or None: a run's verdict, a session's answer in a channel (bin/skilltalk.py)."""
    for line in reversed(text.splitlines()):
        said = line.strip().strip("*`>#- ")
        for word in words:
            if said.upper().startswith(word):
                return word, said[len(word):].strip(" :-—")
    return None


def verdict(done: subprocess.CompletedProcess) -> Tuple[str, str]:
    """(status, notice) of the messenger's run: "sent", "held" with its notice, else "failed" with why."""
    found = marked(done.stdout or "", ("SENT", "HELD", "FAILED"))
    if found:
        return found[0].lower(), found[1]
    lines = [line.strip().strip("*`") for line in (done.stdout or "").splitlines() if line.strip()]
    return "failed", log.one_line(done.stderr or (lines[-1] if lines else "") or f"exit {done.returncode}", 200)


def name_of(target: Session) -> str:
    """Its run's name: "PR Watch · to <the first Jira key in the target's name>", else to the target's name."""
    found = KEY.search(target.get("name") or "")
    return NAME.format(to=found.group(0) if found else target.get("name") or "a session")


def socket_of(target: Session, listed: Sessions, found: Optional[List[Session]] = None) -> str:
    """The socket of the newest process of the target's session id, or "" when none runs. found: listed.sessions(),
    read when not given."""
    row = listed.newest(target.get("session"), listed.sessions() if found is None else found)
    return (row or {}).get("socket") or ""


def send(target: Session, text: str, folder: str, listed: Sessions, flags: Sequence[str] = (),
         found: Optional[List[Session]] = None, mode: str = MODE) -> Tuple[str, str]:
    """The message to the session (target: {name, session, cwd}, e.g. a row of bin/ticketsession.py's chosen()), by
    one `claude -p` run in `folder` (the state folder) to its socket, with the model's `flags`, in permission `mode`
    (the told session's own, so Claude Code does not hold it): (status, notice). listed: Claude Code's session list
    (found: its rows, read when not given)."""
    socket = socket_of(target, listed, found)
    if not socket:
        return UNREACHED, GONE
    claude = tools.find("claude")
    if not claude:
        return "failed", "Claude Code is not installed"
    done = commands.outside([claude, "-p", PROMPT.format(socket=socket, name=target["name"] or "an unnamed session",
                                                         session=target["session"], cwd=target["cwd"], message=text),
                             "--name", name_of(target),
                             "--tools", ",".join(TOOLS), "--allowedTools", *TOOLS, "--permission-mode", mode,
                             "--strict-mcp-config", "--safe-mode", *flags], timeout=SEND_LIMIT, cwd=folder,
                            stdin=subprocess.DEVNULL)
    return verdict(done)
