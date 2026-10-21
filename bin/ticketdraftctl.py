"""pr-watch-ctl.sh's ticket-draft: a New ticket session builds its draft. The command is the New ticket feature's
(bin/newticket/ctl.py), run on the app's host.
    ticketdraftctl.py <chat> set <field>=<value>... | body <file> | edit <KEY> | needs | show"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import chatuses  # noqa: E402,F401  (each use's spec, added)
from newticket import api as newticket  # noqa: E402
import prwatch  # noqa: E402

if __name__ == "__main__":
    sys.exit(newticket.run_ctl(prwatch.HOST, sys.argv[1:]))
