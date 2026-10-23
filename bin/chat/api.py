"""The chat feature: one chat part that any use drives by a spec in code (README.md beside it: what it takes, what it
gives, the files it owns). A use adds its Spec (add_spec); the part gives it the thread, its own session, the box and
the idle end. The dashboard's page for it is dashboard/ui/chat/.

register(host, acts) plugs it in; acts is what reaches outside (bin/chatstart.py)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import addresses, ctl, session, spec, thread  # noqa: E402

Spec, Borrow, add_spec, spec_of, tools_of, SPECS = (spec.Spec, spec.Borrow, spec.add_spec, spec.spec_of, spec.tools_of,
                                                  spec.SPECS)
ctl_words_of, BASE_TOOLS, CTL_WORD = spec.ctl_words_of, spec.BASE_TOOLS, spec.CTL_WORD
Refused, IDLE, NO_ANSWER, refresh = session.Refused, session.IDLE, session.NO_ANSWER, session.refresh
chats, get, read, last_n, attach, see = (thread.chats, thread.get, thread.read, thread.last_n, thread.attach,
                                         thread.see)
run_ctl, owns = ctl.main, ctl.owns                                     # pr-watch-ctl.sh chat, on the host (bin/chatctl.py)


def register(host, acts):
    """After each check of the watcher: a chat held for usage tries again; one whose window ended, or idle for 30
    minutes, ends (its thread kept)."""
    host.on("check", lambda config, state_dir, at: session.sweep(host, config, state_dir, acts, host.clock()))


def routes(host, acts):
    """The dashboard's addresses (addresses.py) on `host`."""
    return addresses.table(host, acts)


def open_chat(host, config, name, args, acts):
    """The chat of use `name` with `args`, opened with its session (the one open already, when there is one). Raises
    KeyError for a name no use gave."""
    spec_of(name)
    found = thread.find_open(config["state_dir"], name, args)
    if found:
        return found
    chat = thread.open_chat(config["state_dir"], name, args, host.clock())
    return session.start(host, config, chat, acts, host.clock())


def send(host, config, chat_id, acts, text="", texts=(), files=(), start=False):
    """Your message (and texts and files) to the chat's session; start: its session starts again first and the unsent
    messages go. Returns the messages added."""
    return session.send(host, config, chat_id, acts, host.clock(), text, texts, files, start)


def post(host, chat_id, kind, text, who="session", **fields):
    """A message in the chat's thread as the session (who: or the app), for a use's own command (its ctl words): the
    message. The tool list limits the session's own `chat` command, not this."""
    return thread.add(host.config()["state_dir"], chat_id, who, kind, text, host.clock(), **fields)


def close(host, config, chat_id, acts):
    """The chat ends, its session with it, the thread kept."""
    chat = thread.get(config["state_dir"], chat_id)
    if chat and chat["state"] != thread.ENDED:
        session.end(config, chat, acts, host.clock(), "closed by you")


undo = session.undo                                    # undo(config, chat_id, n): (True, what it undid) or (False, why)
