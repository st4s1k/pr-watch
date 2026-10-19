#!/usr/bin/env python3
"""The reference repos' command line: its words are the refs plugin's (bin/refs/ctl.py; refs.py with no arguments
prints them), run on the app's host. Sessions, skills and their permission rules name this path.
    refs.py sync | status | ls <repo> [<dir>] | show <repo> <path> | grep [<option>...] <pattern> [<repo>]
            | diff <repo> <from> [-- <path>...] | permalink <repo> <path> [<line>|<from>-<to>]"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from refs import api as refs  # noqa: E402
import prwatch  # noqa: E402

if __name__ == "__main__":
    refs.run_ctl(prwatch.HOST, prwatch.load, sys.argv[1:])
