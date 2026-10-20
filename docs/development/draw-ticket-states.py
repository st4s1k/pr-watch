#!/usr/bin/env python3
"""Writes the docs page of a ticket's states and its picture, docs/how-it-works/ticket-states/README.md and states.svg,
drawn from the tables (bin/tickets/statepage.py). Run it after a change to bin/tickets/states.py, prstates.py or
statelayout.py; a test fails when a file is not the one the tables draw."""
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from tickets import statepage  # noqa: E402

for path, text in ((statepage.PAGE, statepage.page()), (statepage.PICTURE, statepage.picture())):
    with open(os.path.join(REPO, path), "w", encoding="utf-8") as written:
        written.write(text)
