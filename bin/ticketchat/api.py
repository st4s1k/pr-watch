"""The Ticket chat: a ticket's group on My PRs has a chat with the ticket's own PR Watch session, which it borrows
(README.md beside it: what it takes, what it gives, the files it owns). The chat is the chat part (bin/chat/) with this
feature's spec; the session shows its ask, plan, ticket-needed and PR in it through its own commands (`show`).

make_spec(host, acts_of) is the spec, joined to bin/chatuses.py's list; show(host, acts, state_dir, key, kind, text,
who="session", **fields) puts a message of the ticket's session in its chat (bin/ticketchatmirror.py); routes(host) gives
the dashboard its address; plan_text(state_dir, key) is the plan card's text."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from ticketchat import addresses, mirror, spec, summary  # noqa: E402

NAME, SOURCE = spec.NAME, mirror.SOURCE
make_spec = spec.make
show, plan_text = mirror.show, mirror.plan_text
routes = addresses.table                               # routes(host)
line_of = summary.line_of
