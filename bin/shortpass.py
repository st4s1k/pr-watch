"""The short passes' kinds, registered by the top (bin/shortpasses/: the table, what a short pass is), each loaded
only when used: the conflict pass (bin/rebase/), built with the app's host and the short passes' Top
(bin/shorttop.py), and the failing-check pass (bin/checkpass.py) until it moves with its feature. Its other names are
the plugin's, kept for their callers."""
import importlib
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from shortpasses import api  # noqa: E402


def conflict_pass():
    """The rebase feature's conflict pass with what it takes of the top, imported at call time: shorttop imports
    this module."""
    import prwatch
    import shorttop
    from rebase import api as rebase
    return rebase.conflict_pass(prwatch.HOST, shorttop)


api.register_kind("conflict", "conflicts", "conflictQueued", conflict_pass)
api.register_kind("checks", "checks", "checksQueued", lambda: importlib.import_module("checkpass"))

kinds, listed, kind, module, noun, nouns, slot, taken, data, queued, launch_flags = (
    api.kinds, api.listed, api.kind, api.module, api.noun, api.nouns, api.slot, api.taken, api.data, api.queued,
    api.launch_flags)
