"""The terminal plugin: Open terminal on a card: a background review session's tmux window in the page (README.md
beside it). It hooks nothing: the top reaches its modules by name below."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

# ---------- the modules moved in whole (core/moved.py): `from terminal.api import terminal` ----------
from core import moved  # noqa: E402
MODULES = ("terminal",)
__getattr__ = moved.reach(__name__, MODULES)
