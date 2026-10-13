"""The short passes' kinds, registered by the top until each moves with its feature (bin/shortpasses/: the table,
what a short pass is): the conflict pass (bin/conflictpass.py) and the failing-check pass (bin/checkpass.py), each
module loaded only when used. Its other names are the plugin's, kept for their callers."""
import importlib
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from shortpasses import api  # noqa: E402

api.register_kind("conflict", "conflicts", "conflictQueued", lambda: importlib.import_module("conflictpass"))
api.register_kind("checks", "checks", "checksQueued", lambda: importlib.import_module("checkpass"))

kinds, listed, kind, module, noun, nouns, slot, taken, data, queued, launch_flags = (
    api.kinds, api.listed, api.kind, api.module, api.noun, api.nouns, api.slot, api.taken, api.data, api.queued,
    api.launch_flags)
