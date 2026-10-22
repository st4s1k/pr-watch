"""The activity plugin: Activity, Logs and Sessions: the sheets of what PR Watch did (README.md beside it). It hooks
nothing: the top reaches its modules by name below."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

# ---------- the modules moved in whole (core/moved.py): `from activity.api import logread` ----------
from core import moved  # noqa: E402
MODULES = ("logread", "modelweek", "sessionlog")
__getattr__ = moved.reach(__name__, MODULES)
