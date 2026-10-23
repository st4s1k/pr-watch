#!/usr/bin/env python3
"""nowhook.py moved into a plugin; this path stays for the Stop hook in the launch settings of sessions started before the move: it runs `bin/devsession/nowhook.py`."""
import os
import runpy
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

if __name__ == "__main__":
    runpy.run_module("devsession.nowhook", run_name="__main__", alter_sys=True)
