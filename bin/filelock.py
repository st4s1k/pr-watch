"""One writer at a time: `with locked(path):` holds <path>.lock (flock) while it reads, changes and writes `path`.
The lock lives in core (bin/core/files.py); this name stays for the scripts that import it."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core.files import locked  # noqa: E402,F401
