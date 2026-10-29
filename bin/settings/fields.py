"""The rules of the fields Settings checks as you type (GET /api/config sends them) and Save applies (savecheck.py
validate()): one set, so the page and the server never disagree. "least": a whole number of at least this; "off": 0
too (Manual, off, no limit); "most": and at most this; "match": a pattern the text matches; "required": not empty. An
empty field is its default, which is checked instead. "rule" is what the field says under it when its value breaks
it. "choices": [value, label] for a field the page shows as a list (empty: Default); its "match" takes only those
values. FIELDS holds the settings' own; the top adds the fields whose rules other parts keep (bin/setup.py RULES:
each kind's model and effort, the answer kept for a busy queue, how Merge merges)."""
from __future__ import annotations

import os
import re
import sys
from typing import Any, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from settings.defaults import AT_ONCE_MOST, AT_ONCE_QUEUES  # noqa: E402
from settings.hours import HHMM, HOURS_RULE  # noqa: E402
from settings.rows import HOST_OK, one_of  # noqa: E402
from settings.rules import EVERYONE_LEVELS  # noqa: E402

Rule = Dict[str, Any]                                  # one field's rule: its keys above
LABEL_OK = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]*$")
BRANCH_OK = re.compile(r"^[A-Za-z0-9._/-]+$")
FIELDS: Dict[str, Rule] = {
    "github_host": {"match": HOST_OK.pattern, "rule": "a host name, e.g. github.com"},
    "me": {"required": True, "rule": "required"},
    "label": {"match": LABEL_OK.pattern, "rule": "letters, digits, dots, dashes only"},
    "check_interval": {"least": 30, "off": True, "rule": "at least 30 seconds, or Manual"},
    **{f"working_hours.{end}": {"match": HHMM.pattern, "rule": HOURS_RULE} for end in ("from", "to")},
    "after_hours_interval": {"least": 60, "off": True, "rule": "at least 1 min, or Manual"},
    "errors.still_failing_minutes": {"least": 0, "rule": "a whole number of minutes, 0 or more"},
    "jira_site": {"match": "^https://[^/]", "rule": "starts with https://"},   # and a site after it: Save drops a last /
    "auto_review.max_lines": {"least": 1, "off": True, "rule": "a whole number of 1 or more, or empty for no limit"},
    "auto_review.max_per_day": {"least": 1, "off": True, "rule": "a whole number of 1 or more, or empty for no limit"},
    "auto_review.session_minutes": {"least": 1, "rule": "a whole number of minutes, 1 or more"},
    "auto_review.stay_open_minutes": {"least": 0, "rule": "a whole number of minutes, 0 or more"},
    "auto_review.quiet_minutes": {"least": 0, "rule": "a whole number of minutes, 0 or more"},
    "auto_review.max_wait": {"least": 60, "off": True, "rule": "at least 1 min, or Off"},
    **{f"auto_review.at_once.{queue}": {"least": 1, "most": AT_ONCE_MOST, "rule": "a whole number from 1 to "
                                        f"{AT_ONCE_MOST}"} for queue in AT_ONCE_QUEUES},
    "review_level": {"match": one_of(EVERYONE_LEVELS), "choices": EVERYONE_LEVELS,   # its Only when you ask: the
                     "rule": "Full review, Comments only or Not reviewed"},          # switch off
    "update_check_interval": {"least": 300, "off": True, "rule": "at least 5 min, or Off"},
    "merged_keep": {"least": 60, "off": True, "rule": "at least 1 min, or Off"},   # Merged PRs stay for (bin/merged/)
    "keep_logs_days": {"least": 1, "most": 90, "rule": "a whole number of days from 1 to 90"},   # Keep logs for (bin/logs/)
    "update_branch": {"match": BRANCH_OK.pattern, "rule": "a branch name, e.g. main or origin/main"},
}


def whole(value: Any) -> Optional[int]:
    """A whole number (5, 5.0 or "5") as an int; None for anything else (True, 5.5, "5 s")."""
    if isinstance(value, bool) or isinstance(value, float) and not value.is_integer():
        return None
    try:
        return int(value)
    except (TypeError, ValueError):
        return None


def rule_broken(rule: Rule, value: Any) -> Optional[str]:
    """What a field says under it when `value` breaks its `rule`, or None. The caller puts in the default for an empty
    value first; the page does the same check as you type."""
    text = "" if value is None else str(value).strip()
    if not text:
        return rule["rule"] if rule.get("required") else None
    if "match" in rule:
        return None if re.search(rule["match"], text) else rule["rule"]
    if "least" not in rule:
        return None
    number = whole(value)
    fits = number is not None and (number >= rule["least"] or rule.get("off") and number == 0) \
        and number <= rule.get("most", number)
    return None if fits else rule["rule"]


def broken(key: str, value: Any) -> Optional[str]:
    """The rule of the settings' own field `key` (FIELDS) that `value` breaks, or None."""
    return rule_broken(FIELDS[key], value)


def creatable(path: str) -> bool:
    """True when the folder exists or its nearest existing parent is writable."""
    path = os.path.expanduser(path)
    while path and not os.path.exists(path):
        path = os.path.dirname(path)
    return bool(path) and os.path.isdir(path) and os.access(path, os.W_OK)
