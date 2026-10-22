"""The check interval as the header's picker and the panel's menu set it: its presets, its words and its rule.

A preset or a duration typed in the panel's menu is taken when it keeps Settings' rule for that key (bin/settings/
FIELDS), so the picker can never save what Settings would refuse."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "bin"))
import settings.api as settings_api  # noqa: E402

PRESETS = (0, 60, 300, 900, 1800, 3600)            # the header's Manual (0) 1m 5m 15m 30m 1h
KEYS = {"check": "check_interval", "after": "after_hours_interval"}


def text(seconds):
    """60 -> "1 min", 3600 -> "1 h", 0 -> "manual"."""
    seconds = int(seconds)
    if not seconds:
        return "manual"
    if seconds % 3600 == 0:
        return f"{seconds // 3600} h"
    return f"{seconds // 60} min" if seconds % 60 == 0 else f"{seconds} s"


def refused(key, seconds):
    """The rule that `seconds` breaks for config key `key` (check_interval, after_hours_interval), or None."""
    if isinstance(seconds, bool) or not isinstance(seconds, int):
        return settings_api.FIELDS[key]["rule"]
    return settings_api.broken(key, seconds)


def rules():
    """The page's copy of the two rules, for the panel's duration field as you type: {check, after}."""
    return {name: settings_api.FIELDS[key] for name, key in KEYS.items()}
