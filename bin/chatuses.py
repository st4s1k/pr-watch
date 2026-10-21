"""Every use of the chat part (bin/chat/), its spec added: the one list. Each process that runs a chat (the watcher, the
dashboard, a session's `pr-watch-ctl.sh chat`) imports this module, so all of them know the same specs; a use adds its
module to USES: New ticket's and the Ticket chat's."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chat import api as chat  # noqa: E402
from newticket import api as newticket  # noqa: E402
import prwatch  # noqa: E402
from ticketchat import api as ticketchat  # noqa: E402


def ticket_acts():
    """What an answer typed in the Ticket chat goes through, My tickets' own (bin/ticketstart.py), loaded when one goes."""
    import ticketstart
    return ticketstart.ACTS


USES = (newticket.SPEC, ticketchat.make_spec(prwatch.HOST, ticket_acts))   # each a chat.Spec


def add_all(uses=USES):
    """Each spec of `uses` added to the chat part; the specs by name."""
    for spec in uses:
        chat.add_spec(spec)
    return chat.SPECS


add_all()
