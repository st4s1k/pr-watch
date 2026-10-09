"""The rows of Settings' lists, the groups, the rules and the repos: the rule each row keeps. Save applies them
(savecheck.py validate()), and the page checks each row as you type by the same table (GET /api/config sends ROW_RULES
as "rowRules"; dashboard/ui/rowcheck/). A problem names its own row: "groups.<name>", "rules.<i>" or "repos.<i>", i its
place in the list as sent (a group by its name: a page reads number-like names first), so one mistake marks one row,
never the whole list.
Why: the maintainer, "when I mess up a field in settings, everything (many fields) become red, and when I fix it, red
doesn't go away until I save": one rule's problem turned every rule and group red until the next Save."""
from __future__ import annotations

import re
import sys
from typing import Any, Collection, Dict, List, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from settings.rules import LEVEL_NAMES, RULE_KEYS, RULE_SWITCHES, rule_rank  # noqa: E402

HOST_OK = re.compile(r"^[A-Za-z0-9.-]+(:[0-9]+)?$")
REPO_OK = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")
NAME_OK = re.compile(r"^[A-Za-z0-9_-]+$")
GROUP_OK = re.compile(r"^[^\s@,][^,]{0,59}$")
LOGIN_OK = re.compile(r"^[A-Za-z0-9][A-Za-z0-9_-]{0,62}(\[bot\])?$")


def one_of(choices: Sequence[Sequence[str]]) -> str:
    """The pattern a list's value matches ([value, label] choices): only those values."""
    return "^(" + "|".join(re.escape(value) for value, _ in choices) + ")$"


# "rule": what the row says under it, each {} a value (the group, the rule's number, the login); "match": the pattern
# the value matches; "keys": a rule row sets at least one of them
ROW_RULES = {
    "group_name": {"match": GROUP_OK.pattern, "rule": 'group name "{}": 1 to 60 characters, no comma, not starting with @'},
    "group_login": {"match": LOGIN_OK.pattern, "rule": "group {}: not a GitHub login: {}"},
    "group_empty": {"rule": "group {}: add at least one login"},
    "rule_both": {"rule": "rule {}: a login or a group, not both"},
    "rule_group": {"rule": "rule {}: no group named {}"},
    "rule_login": {"match": LOGIN_OK.pattern, "rule": "rule {}: not a GitHub login: {}"},
    "rule_level": {"rule": "rule {}: Full review, Comments only, Only when you ask or Not reviewed"},
    "rule_sets": {"keys": RULE_KEYS, "rule": "rule {}: set what it changes (review level, approval or conflicts)"},
    "rule_where": {"keys": ("repo", "author", "group"),
                   "rule": "rule {}: pick a repo, a login or a group (for everyone, use the settings above)"},
    "repo": {"match": REPO_OK.pattern, "rule": "owner/name"},
    "repo_name": {"match": NAME_OK.pattern, "rule": "short name must be unique, letters/digits/dashes"},
    "repo_host": {"match": HOST_OK.pattern, "rule": "host must be a host name"},
}


def say(kind: str, *values: Any) -> str:
    return ROW_RULES[kind]["rule"].format(*values)


def fits(kind: str, text: str) -> bool:
    return bool(re.search(ROW_RULES[kind]["match"], text))


def review_rules(raw: Dict[str, Any]) -> Tuple[Dict[str, List[str]], List[Dict[str, Any]], Optional[Tuple[str, str]]]:
    """(groups, rules, problem) from a raw config: the groups {name: [logins]} and the rules on (repo, author) as
    Save writes them (empty parts left out), and the first problem as (field, text) or None. A rule names at most
    one of a login and a group, a group that exists, and sets at least one of RULE_KEYS."""
    groups, rules = {}, []
    empty = lambda value: value is None or isinstance(value, str) and not value.strip()   # its default: none
    given_groups = raw["groups"] if isinstance(raw.get("groups"), dict) else {}
    if not empty(raw.get("groups")) and not isinstance(raw.get("groups"), dict):
        return {}, [], ("groups", "groups: a name and its logins each")
    if not empty(raw.get("rules")) and not isinstance(raw.get("rules"), list):
        return {}, [], ("rules", "rules: a list")
    for name, logins in given_groups.items():
        field, name = f"groups.{name}", str(name).strip()   # the key as config.json has it
        logins = [str(login).strip() for login in (logins if isinstance(logins, list) else [])
                  if str(login).strip()]
        if not fits("group_name", name):
            return groups, rules, (field, say("group_name", name))
        bad = [login for login in logins if not fits("group_login", login)]
        if bad or not logins:
            return groups, rules, (field, say("group_login", name, bad[0]) if bad else say("group_empty", name))
        groups[name] = list(dict.fromkeys(logins))
    given_rules = raw["rules"] if isinstance(raw.get("rules"), list) else []
    shown = sorted(range(len(given_rules)), key=lambda at: (-rule_rank(given_rules[at])   # Settings' order: the
                                                    if isinstance(given_rules[at], dict) else 0, -at))   # most specific on top, the later higher
    for index, rule in enumerate(given_rules):
        rule = rule if isinstance(rule, dict) else {}
        cleaned = {key: str(rule[key]).strip() for key in ("repo", "author", "group") if str(rule.get(key) or "").strip()}
        field, number = f"rules.{index}", shown.index(index) + 1   # its number as Settings shows it
        if "author" in cleaned and "group" in cleaned:
            return groups, rules, (field, say("rule_both", number))
        if "group" in cleaned and cleaned["group"] not in groups:
            return groups, rules, (field, say("rule_group", number, cleaned["group"]))
        if "author" in cleaned and not fits("rule_login", cleaned["author"]):
            return groups, rules, (field, say("rule_login", number, cleaned["author"]))
        if rule.get("review_level") not in (None, ""):
            if rule["review_level"] not in LEVEL_NAMES:
                return groups, rules, (field, say("rule_level", number))
            cleaned["review_level"] = rule["review_level"]
        for key in RULE_SWITCHES:
            if isinstance(rule.get(key), bool):
                cleaned[key] = rule[key]
        for kind in ("rule_sets", "rule_where"):
            if not any(key in cleaned for key in ROW_RULES[kind]["keys"]):
                return groups, rules, (field, say(kind, number))
        rules.append(cleaned)
    return groups, rules, None


def repo_problem(repo: str, name: str, host: str, names: Collection[str]) -> Optional[str]:
    """The rule a repo row breaks, or None: owner/name, a short name not in `names` (the rows before it), a host
    name when it has its own host. The folder is checked by Save alone (savecheck.py validate())."""
    if not fits("repo", repo):
        return say("repo")
    if not fits("repo_name", name) or name in names:
        return say("repo_name")
    if host and not fits("repo_host", host):
        return say("repo_host")
    return None
