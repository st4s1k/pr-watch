"""The skills plugin: the skills PR Watch installs: where each lives, the old copies, a skill's steps, the channels'
end and the ticket board (README.md beside it). It hooks nothing: the top reaches its modules by name below."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

# ---------- the modules moved in whole (core/moved.py): `from skills.api import channelsgone` ----------
from core import moved  # noqa: E402
MODULES = ("channelsgone", "skillauthor", "skillfiles", "skillold", "skillsteps", "skilltree", "ticketboard")
__getattr__ = moved.reach(__name__, MODULES)
