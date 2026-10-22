"""The cards plugin: what a PR's card says that is no other plugin's: who opened it, your PR's commits, the ticket it
names (README.md beside it). It hooks nothing: the top reaches its modules by name below."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

# ---------- the modules moved in whole (core/moved.py): `from cards.api import authors` ----------
from core import moved  # noqa: E402
MODULES = ("authors", "minechecks", "minecommits", "recency", "ticketkey")
__getattr__ = moved.reach(__name__, MODULES)
