"""Settings, a plugin (README.md beside it: what it takes, what it gives, the files it owns): config.json read and
filled in with its defaults, Save's check of every field and Save itself, the rules (a PR's settings resolved per repo
and author) and their check, and the switches the pages flip, with their "?" words.

It hooks the routes point (the rules' check as you edit them) and fires Save's two (save.compare, save.done); the
rest the top calls here, and it wires the host's config() to its loading (prwatch.HOST). The functions that need the
host take it first. Each name is typed where it is defined; tests/typecheck.py checks the types."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from settings import (defaults, fields, hours, loading, rulecheck, rows, rules, rulesroute, save,  # noqa: E402
                      savecheck, switches, switchhelp)


def register(host: Host) -> None:
    """POST /api/rules/check on the host's routes point: the rules' check and grid for the form as edited."""
    host.on("routes", lambda: rulesroute.routes(host))


# config.json: its keys' defaults, where it is, as saved, and filled in (a feature's block from the host's settings
# point); auto_review.at_once's queues and its most
DEFAULTS, AUTO_DEFAULTS, AT_ONCE_MOST, AT_ONCE_QUEUES = (defaults.DEFAULTS, defaults.AUTO_DEFAULTS,
                                                         defaults.AT_ONCE_MOST, defaults.AT_ONCE_QUEUES)
config_path, read_raw, SETUP_HINT = loading.config_path, loading.read_raw, loading.SETUP_HINT
load, last_good, settings_or_defaults = loading.load, loading.last_good, loading.settings_or_defaults
config_broken, expand, reread, repo_entry = loading.config_broken, loading.expand, loading.reread, loading.repo_entry
# the working hours as saved, and the rule of a time of day
HOURS_RULE, hhmm, hours_of, hours_on, hours_moved = (hours.HOURS_RULE, hours.hhmm, hours.hours_of, hours.hours_on,
                                                     hours.hours_moved)
working_hours = hours.working_hours                   # the hours at a time: active, the window and its words
# Save's check: each field's rule, and every field of a config checked (what other parts keep: SaveParts)
FIELDS, broken, SaveParts, validate = fields.FIELDS, fields.broken, savecheck.SaveParts, savecheck.validate
# Save: config.json written, each change in settings.log, then the save.done point; the keys a save changes, in words
save_config, config_changes, change_text = save.save_config, save.config_changes, save.change_text
# Settings' list rows: the rule each row keeps (the page checks them as you type), and the patterns a preset's take
ROW_RULES, HOST_OK, NAME_OK, REPO_OK = rows.ROW_RULES, rows.HOST_OK, rows.NAME_OK, rows.REPO_OK
one_of, review_rules = rows.one_of, rows.review_rules
# the rules: a PR's settings resolved per repo and author, the most specific winning; why one waits for you to ask
LEVEL_NAMES, RULE_KEYS, RULE_SWITCHES = rules.LEVEL_NAMES, rules.RULE_KEYS, rules.RULE_SWITCHES
AUTO, ASKED = rules.AUTO, rules.ASKED
SWITCH_WORDS = {key: (switchhelp.lowered(key), off) for key, off in rules.SWITCH_OFF_WORDS.items()}   # a rule's switch: on, off
pr_settings, auto_off, anyone_on = rules.pr_settings, rules.auto_off, rules.anyone_on
# the rules' check and the effective grid (POST /api/rules/check answers it), and the page's words for the groups
RULE_PAGE, rules_table = rulecheck.PAGE, rulecheck.table
# the switches the pages, the panel and pr-watch-ctl.sh flip, and their "?" words
SWITCH_ACTIONS, PAGE_SWITCHES, page_name, flip = (switches.SWITCHES, switches.PAGE_NAMES, switches.page_name,
                                                  switches.flip)
switch_words, switch_name, switch_row = switchhelp.words, switchhelp.name, switchhelp.row
# every switch is kept as {"on": …}: the one reader, an older config in the new shape, and the update's one move of it
switch_on, switches_moved, move_switches = switches.on, switches.moved, save.move_switches

# ---------- the modules moved in whole (core/moved.py): `from settings.api import intervals` ----------
from core import moved  # noqa: E402
MODULES = ("intervals",)
__getattr__ = moved.reach(__name__, MODULES)
