"""What a ticket's session says through pr-watch-ctl.sh (ask, step planned, step pr, ticket-needed) shown in the ticket's
chat on My PRs (bin/ticketchat/): the message as the app's host and chat acts show it. Never raises (ticketchat.show())."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
from ticketchat import api as ticketchat  # noqa: E402


def show(state_dir, key, kind, text, who="session", **fields):
    """A message of `kind` in the chat of ticket `key`'s story; `who` the session, or the app for a status line."""
    try:
        import chatstart                                  # here: loaded with its uses, only a command that shows needs it
    except Exception as failure:                          # the command that said it still succeeds
        prwatch.HOST.report(ticketchat.SOURCE, "warning", f"{key}: the ticket's chat could not load: {failure}", state_dir=state_dir)
        return
    ticketchat.show(prwatch.HOST, chatstart.ACTS, state_dir, key, kind, text, who=who, **fields)
