# settings

What you set and how PR Watch reads it: config.json with its defaults, Save's check of every field, the rules (a PR's
settings per repo and author) and the switches. One job per module:

- `defaults.py`: config.json's keys and their defaults.
- `loading.py`: config.json read: where it is, as saved, filled in with its defaults and each feature's block; the
  switches read again during a check.
- `hours.py`: the working hours as config.json keeps them, also as a config from before kept them.
- `fields.py`: each field's rule, as the page checks it while you type and Save applies it.
- `savecheck.py`: Save's check of every field. What other parts keep comes in as `SaveParts`.
- `save.py`: Save itself: config.json written in one step, each change in `settings.log`, then the host's `save.done`
  point; the keys compared as the features read them (the `save.compare` point).
- `rows.py`: the rule each row of Settings' lists keeps (groups, rules, repos).
- `rules.py`: a PR's settings resolved per repo and author, the most specific winning.
- `rulecheck.py`: the rules' check and the effective grid, and the page's words for the four groups.
- `rulesroute.py`: `POST /api/rules/check`, that check for the Settings form as edited.
- `switches.py`: the switches the pages, the panel and pr-watch-ctl.sh flip.
- `switchhelp.py`: the one switch table: every switch's name, flow step, config key and words ("?" and Automation).

DECISIONS.md: "Settings resolve per repo and author", "The rules are four groups, checked as they are edited",
"An empty setting means its default", "A config.json that does not parse takes nothing down", "Settings shows Save
only after a change, and checks each field as you type with the rules Save applies".

## What it takes

- From the host (`core/host.py`): `settings()`, each feature's block of config.json with its defaults; `log()`, the
  line a save writes in `settings.log`; Save's two points, which it fires: `save.compare` (each feature's keys as its
  parts read them) and `save.done` (what a feature does after a save: the reviews drop what a switch turned off
  stops). The read of config.json, Save, Save's check and the rules' address take the host first. Save's check needs
  the `errors` and `auto_merge` blocks there, and `auto_merge.method` among the rules it is given: the app's host has
  both. A feature's whole numbers (a rule with "least" under its block's name: `errors.still_failing_minutes`,
  `tickets.at_once`) are checked and written into its block, each left out taking the block's default.
- From core: `core.installed` (where this copy is, so where config.json is and the state folder's default),
  `core.log` (`one_line`), `core.host` (the host's type).
- From the top, as an argument: Save's check takes `SaveParts` from `bin/setup.py`: every field's rule (`FIELDS` and
  the fields other parts keep: each kind's model and effort, the answer kept for a busy queue, how Merge merges),
  automatic review's settings as Save keeps them (`bin/reviewsave.py`), what is wrong with an update branch
  (the updates' `fetched_ref`), and GitHub's checks of a clean config.
- From the environment: `PR_WATCH_CONFIG` (another config.json than `~/.pr-watch/config.json`, read only by `core/home.py`) and `PR_WATCH_ANY_CONFIG=1` (the uninstall: a
  config.json that does not parse gives the last good one).

## What it gives

It hooks one point, `routes`: `POST /api/rules/check` (it is in `FEATURES` in `bin/prwatch.py`), and fires Save's two,
`save.compare` and `save.done`. The rest the top calls: `bin/prwatch.py` wires the host's `config()` to
`settings_or_defaults` and keeps its old names (`prwatch.load`, `prwatch.expand`, `prwatch.DEFAULTS`,
`prwatch.pr_settings`, `prwatch.save_config` …) bound to the app's host, so their callers go on as before. A test
that patches `prwatch.load` reaches only the callers of `prwatch.load`: the host's `config()` and `prwatch.reread()`
read through the feature; patch `prwatch.settings_or_defaults` to reach `config()`. Each name is typed.

| Name | What it gives | Who calls it |
|---|---|---|
| `register(host)` | the rules' check for the form as edited, on the routes point | `bin/prwatch.py` (`FEATURES`) |
| `DEFAULTS`, `AUTO_DEFAULTS` | config.json's keys and automatic review's, each with its default | prwatch (kept), `bin/setup.py`, `bin/reviewsave.py`, `bin/background.py`, … |
| `AT_ONCE_MOST`, `AT_ONCE_QUEUES` | the most passes at once per queue, and the queues | prwatch (kept): `bin/busyfront.py`, `bin/reviews/reviewqueues.py`, `dashboard/server.py` |
| `config_path()`, `read_raw()`, `SETUP_HINT` | where config.json is, config.json as saved, what to do when there is none | prwatch (kept): `bin/setup.py`, `dashboard/server.py`, `dashboard/configundo.py`, … |
| `load(host, allow_missing)`, `last_good(host)`, `settings_or_defaults(host)` | the config filled in; the version before the last save while config.json does not read; the one or the other | the host's `config()`; prwatch (kept): nearly every part of the top |
| `config_broken(host)` | what keeps config.json from being read, in one line, or None | prwatch (kept): `bin/setup.py`, `dashboard/server.py`, `dashboard/settingsread.py`, … |
| `expand(host, raw)`, `repo_entry(config, entry)` | a raw config filled in; one repo's entry filled in | prwatch (kept): `bin/minereview.py`, … |
| `reread(host, config, repo)` | the switches read again during a check, the rest as the check began | prwatch (kept): `bin/pr-watchd.py`, `bin/background.py`, …; `bin/shortpasses/` |
| `HOURS_RULE`, `hhmm`, `hours_of`, `hours_on`, `hours_moved` | the working hours as saved, and the rule of a time of day | prwatch (kept): `dashboard/server.py`, `dashboard/settingsread.py`, prwatch's hours |
| `working_hours` | the working hours at a time: on, the window, active and its words | prwatch (kept), My tickets' flow (`bin/tickets/ticketflow.py`) |
| `FIELDS`, `broken(key, value)` | the rules of the settings' own fields; the rule a value breaks | `bin/setup.py` (`RULES`), `bin/settings/intervals.py`, `dashboard/server.py` (presets) |
| `SaveParts`, `validate(host, parts, raw, remote)` | Save's check of every field: the errors by field, and the config as Save writes it | `bin/setup.py` `validate()`, with the top's parts |
| `save_config(host, raw, backup, by)` | config.json written, each change in `settings.log` with who made it, then the `save.done` point | prwatch (kept): `dashboard/server.py`, `bin/setup.py`, `bin/phone/` (its `Top`), … |
| `config_changes(host, old, new, values)`, `change_text(key, old, new)` | the keys a save changes, as the features read them; one change in words | prwatch (kept): `dashboard/configundo.py` (Undo last save's preview) |
| `ROW_RULES`, `HOST_OK`, `NAME_OK`, `REPO_OK`, `one_of`, `review_rules` | the rule each row keeps; the patterns of a host, a short name, owner/name; a list's values as a pattern; the groups and rules as Save writes them | `dashboard/settingsread.py`, `dashboard/server.py` (presets), `bin/busyfront.py`, `bin/setup.py` (the reviews' model rules) |
| `LEVEL_NAMES`, `RULE_KEYS`, `RULE_SWITCHES`, `SWITCH_WORDS`, `AUTO`, `ASKED` | the four answers, the keys a rule may set, its switches and their words, the key of "reviewed by itself", why one waits | prwatch (kept): `bin/watch-prs.py`, `bin/pr-watchd.py`, `dashboard/server.py`, `dashboard/pages.py` |
| `pr_settings`, `auto_off`, `anyone_on` | a PR's settings and what decided each; why it waits for you to ask; whether any PR starts by itself | prwatch (kept): `bin/background.py`, `bin/watch-prs.py`, `bin/autotakes.py`, …; `bin/shortpasses/`, `bin/rebase/` |
| `RULE_PAGE`, `rules_table(config)` | the page's words for the four groups; the rules' check and the effective grid | `dashboard/pages.py`, `tests/test_rules.py` |
| `SWITCH_ACTIONS`, `flip`, `PAGE_SWITCHES`, `page_name` | the switches the commands flip, the flip, the pages' names of them (table ids) and the name settings.log gives one | `prwatch.py set-auto-…`, `dashboard/server.py` |
| `switch_on(config, id)`, `switches_moved(raw)` | the one reader of a switch kept as `{"on": …}`; an older config (a boolean, auto_review's `enabled`) in the new shape | `bin/prwatch.py`, `dashboard/server.py`, `dashboard/settingsread.py` |
| `move_switches(host, dry)` | the update's one move of an older config.json to `{"on": …}`, one line in settings.log; None when nothing moves | `bin/reapply.py` |
| `switch_words()`, `switch_name(id)`, `switch_row(id)` | the switch table for the page; one switch's name; one switch's row | `dashboard/pages.py`, `bin/prswitches.py`, `bin/tickets/statemap.py`, `bin/checksteps/acts.py` |

## The files it owns

- `config.json` (`~/.pr-watch/config.json`, or `$PR_WATCH_CONFIG`: `core/home.py` names it): read here. `state_dir` is not a
  setting: it is the config's folder, and a save never writes it.
- `config.json.bak`: read here as the last good config.

Save writes them (`save.py`): config.json whole, the version before to config.json.bak (one that did not parse to
config.json.broken), and one `settings.log` line per save that changes something.

## Its tests

`tests/` in this folder, plain functions or on the test kit: seconds, no install, no Chrome. `test_api.py` checks
the contract: the names above, each typed, and pyright finds no fault in the modules (`tests/typecheck.py`, on this
Mac only), and that it hooks only the routes point. Then `test_loading.py`, `test_save.py`, `test_savecheck.py`,
`test_rules.py`, `test_rulesroute.py`, `test_rows.py`, `test_hours.py`, `test_switches.py`, `test_switchhelp.py`.
The top's parts keep theirs: `tests/test_rules.py` (the queue, the cards, Review now), `tests/test_switchhelp.py` (the
page and every switch's "?"), `tests/test_kit.py` (the app's host reads its config here, serves the rules' check,
and hands Save's points to the reviews), `tests/test_decisions.py` and `tests/test_reviewmodels.py` (Save with the
top's parts).

## Still at the top, and why

- `bin/setup.py` `RULES`, `page_defaults` and `validate()`: they put the fields other parts keep (the reviews' models,
  the busy queue's answer, Merge's method) next to the settings' own, and give Save's check the top's parts.
- prwatch's `set-auto-review-hours` (it saves through `save_config`).
