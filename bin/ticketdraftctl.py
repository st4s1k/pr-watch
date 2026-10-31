"""pr-watch-ctl.sh's ticket-draft, ticket-needed and ticket-needed-done: the New ticket feature's commands, run on the app's
host. ticket-draft: a New ticket session builds its draft (bin/newticket/ctl.py). ticket-needed: a ticket's session says
a ticket is needed, or takes the ask back (bin/newticket/neededctl.py; it is given the chat mirror's show).
    ticketdraftctl.py <chat> set <field>=<value>... | body <file> | edit <KEY> | needs | show
    ticketdraftctl.py needed <KEY> --what "<line>" --why "<line>" | needed done <KEY> <id> --why "<line>"
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import chatuses  # noqa: E402,F401  (each use's spec, added)
from newticket import api as newticket  # noqa: E402
import prwatch  # noqa: E402


def needed():
    """`needed ...`: neededctl's command line, with the chat mirror's show (its parts load only here)."""
    import ticketchatmirror
    from newticket.api import neededctl
    return neededctl.main(prwatch.load()["state_dir"], sys.argv[2:], ticketchatmirror.show)


if __name__ == "__main__":
    sys.exit(needed() if sys.argv[1:2] == ["needed"] else newticket.run_ctl(prwatch.HOST, sys.argv[1:]))
