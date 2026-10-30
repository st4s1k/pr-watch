"""pr-watch-ctl.sh's chat: how a chat's session shows a message in the thread (the only way it does). The word is the
part's (spec.CTL_WORD); the tools a session may use are its spec's (spec.tools_of()): any other kind is refused, so a
session cannot make up a card or a button. Its command line is bin/chatctl.py, which gives the app's host.
    chat <id> <kind> "<text>" [--file <path>] [--old <before> --new <after> --undo <token>] [--source <label>=<link>]...
Exit 2 for a kind that is not a tool of this chat, a chat that is not there or has ended, and a command that does not
read. It prints the message it kept."""
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import session, spec as specs, thread  # noqa: E402

SESSION_ENV = "CLAUDE_CODE_SESSION_ID"                 # set in a Claude Code session's commands: the chat it may post to

USAGE = ('usage: pr-watch-ctl.sh chat <id> <kind> "<text>" [--file <path>] [--old <before> --new <after> '
         '--undo <token>] [--source <label>=<link>]...')
CODE_OR_BREAK = re.compile(r"(`[^`]*`)|\\n")             # a span in backticks stays as written; a `\\n` outside one is a line break
VALUES = {"--file": "file", "--old": "old", "--new": "new", "--undo": "undo"}


def breaks(text):
    """`text` with each literal `\\n` outside backticks made a real line break (a session's one-line command spells them so)."""
    return CODE_OR_BREAK.sub(lambda found: found.group(1) or "\n", text)


def parse(argv):
    """(id, kind, text, fields) of `argv` after the word; the fields: file, old, new, undo and sources [{label, link}].
    Raises ValueError with why."""
    if len(argv) < 2:
        raise ValueError(USAGE)
    chat_id, kind, rest = argv[0], argv[1], list(argv[2:])
    text = breaks(rest.pop(0)) if rest and not rest[0].startswith("--") else ""
    fields, sources = {}, []
    while rest:
        option = rest.pop(0)
        if (option not in VALUES and option != "--source") or not rest:
            raise ValueError(USAGE)
        value = rest.pop(0)
        if option == "--source":
            label, _, link = value.partition("=")
            sources.append({"label": label, "link": link})
        else:
            fields[VALUES[option]] = value
    return chat_id, kind, text, dict(fields, **({"sources": sources} if sources else {}))


def owns(chat, environ):
    """True unless `environ` names a Claude Code session other than the chat's: a session uses only its own chat."""
    return not environ.get(SESSION_ENV) or environ[SESSION_ENV] == chat.get("session")


def main(host, argv, environ=os.environ):
    """Runs `chat <id> <kind> ...` on the host; returns the exit code. A Claude Code session (`environ` names it) posts
    only to its own chat."""
    try:
        chat_id, kind, text, fields = parse(argv)
    except ValueError as why:
        print(why, file=sys.stderr)
        return 2
    config = host.config()
    state_dir = config["state_dir"]
    chat = thread.get(state_dir, chat_id)
    if not chat or chat["state"] == thread.ENDED:
        print(f"chat {chat_id} is not open", file=sys.stderr)
        return 2
    if specs.spec_of(chat["spec"]).borrow:             # a Resume gives the session it borrows a new id
        chat = session.refresh(config, chat, host.clock())
    if not owns(chat, environ):
        print(f"chat {chat_id} is not this session's chat", file=sys.stderr)
        return 2
    tools = specs.tools_of(specs.spec_of(chat["spec"]))
    if kind not in tools:
        print(f"{kind} is not a tool of this chat; its tools: {', '.join(tools)}", file=sys.stderr)
        return 2
    path = fields.pop("file", "")
    if path and (not os.path.isfile(path) or os.path.getsize(path) > thread.MAX_FILE):
        print(f"{path} is not a file, or it is over {thread.MAX_FILE >> 20} MB", file=sys.stderr)
        return 2
    message = thread.add(state_dir, chat_id, "session", kind, text, host.clock(), **fields)
    if path:
        with open(path, "rb") as source:
            kept = thread.attach(state_dir, chat_id, message["n"], source.read(), path)
        thread.mark(state_dir, chat_id, message["n"], file={"name": os.path.basename(path), "path": kept})
    print(f"kept {kind} #{message['n']}")
    return 0
