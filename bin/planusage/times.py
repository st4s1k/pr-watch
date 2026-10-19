"""The times the plan's answer and the Usage tab use: ISO text in, datetimes and stamps out."""
import sys
from datetime import datetime, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402


def moment(text):
    """A datetime with its zone from the plan's ISO time ("2026-10-08T08:00:00.123456+00:00", or ending in Z)."""
    return datetime.fromisoformat(str(text).replace("Z", "+00:00")).astimezone(timezone.utc)


def stamp(when):
    """A datetime as PR Watch's stamp (core/clock.py)."""
    return when.astimezone(timezone.utc).strftime(clock.STAMP)
