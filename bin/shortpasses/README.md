# shortpasses

The frame each kind of short pass runs in. A short pass is a short session on a PR that does one job and posts no
review: no claim, no lock, no approval, no triage note of its own. It waits in line after the full reviews of its
queue, apart from Review now, Go first and your order. Two kinds today:

- the conflict pass: suggests how to resolve a conflict with main (`bin/rebase/`: `conflictpass.py`, and the check).
- the failing-check pass: investigates the failing checks at the PR's head and suggests a fix (`bin/checkpass.py`).

Each kind registers in one table, by the key that carries its data in its queue entry and its session's record
(`conflict`, `checks`). Its own pass stays with its feature. The top registers both (`bin/shortpass.py`): the
conflict pass built with the host and the top's `Top`, the failing-check pass until it moves. The frame moved in
from the top (the item "Move-out: the short passes").

## What it takes

- From core: `core.host` (its type), `core.log` (`one_line`).
- From the settings feature's api: `pr_settings` (a PR's switches) and `reread` (the switches as they are now).
- From the host, as an argument of `run_looks`: `log` (actions.log) and `report` / `recovered` (the Errors panel).
- From the top, as a `Top` (`top.py`; the app's is `bin/shorttop.py`): automatic review's decision and its daily
  count, the queue, a PR's own folder, and a session's pass begun and over. Each goes to the reviews when they move.
- From each kind's module, loaded only when used: its words (`NOUN`, `GONE`, `AGAIN`, `SETTING`, `SOURCE`,
  `FAILED`), its look (`look`, `READS`), `still_due`, `prompt`, `allowed_tools`, maybe `denied_tools`, and its
  commands (`command`, maybe `READ_COMMANDS`). `shortpass.py` says each.

## What it gives

It hooks no point. Each name is typed.

| Name | What it does | Who calls it |
|---|---|---|
| `register_kind(key, listed, card, load)` | a kind in the table: its key, the queue listing's key for it, a card's key for its entry in line, its module's loader | `bin/shortpass.py` |
| `kinds()`, `listed(key)` | the kinds' keys, in the order registered; the queue listing's key of one | `bin/background.py` |
| `kind(entry)`, `module(entry)`, `noun(entry)`, `nouns()` | the kind a queue entry or a session's record is (None for a review), its module, how the logs name it | `bin/background.py`, the review sessions' modules |
| `slot(entry)`, `taken(entry)`, `data(short)` | a short pass in line: `{kind: its data}`, its drop `{kind: True}`, the data | `bin/background.py`, `bin/passstop.py` |
| `queued(listing, key)` | a card's short passes in line, under each kind's card key | `dashboard/server.py`, `dashboard/mine.py` |
| `launch_flags(module, spelled)` | Claude Code's flags that refuse what the kind denies | `bin/background.py` |
| `folder_flags(own)` | Claude Code's flag that makes a short pass's own folder one of its folders, to grep its saved log | `bin/reviews/launch.py` |
| `command_of(action)` | a kind's command (`<key>-start`, a read, `<key>-end [--none]`): its kind, usage and check; None for another; only a read loads its kind | `bin/watch-prs.py` |
| `run_command(top, config, action, args, pr_args, session_arg)` | runs one, exits with its code; a start that works marks the pass begun, an end makes it over | `bin/watch-prs.py` |
| `wanted(config, repo, author, mine, setting)` | the kind's switch on for the PR, and not a Not reviewed PR of another | the kinds' modules |
| `decide(top, config, repo, pr, setting, noun, background_on, queue, data)` | a pass decided as an event: in line now, at the hours' start, or only said | the kinds' modules |
| `run_looks(host, top, config, reads, background_on, ran_ok, full_list, event, swapped, at)` | each kind's look at each repo the check read well | `bin/pr-watchd.py` |
| `Top` | what the top's parts must be (`top.py`) | `bin/shorttop.py`, its test |

The callers at the top use the table through `bin/shortpass.py`, which keeps its old names.

## The files it owns

None. The queue entries and session records with a kind's key are the review sessions' (`bin/background.py`).

## Its parts

| File | Job |
|---|---|
| `api.py` | what it gives |
| `shortpass.py` | the kinds' table, and what a short pass is |
| `shortcommands.py` | the kinds' commands, as `watch-prs.py` runs them |
| `shortevent.py` | a short pass decided as an event |
| `shortlooks.py` | the looks, a step of the watcher's check |
| `top.py` | what it takes of the top (`Top`) |

## Its tests

`tests/` in this folder, seconds: no install, no dashboard, no Chrome, none of the app's kinds.
`test_shortpasses.py`: two kinds of the test's own, through the table, the commands, the decision and the looks, on
the test kit. `test_api.py`: the contract, the names above, each typed, and pyright finds no fault in the modules
(`tests/typecheck.py`, on this Mac only). The top keeps `tests/test_shorttop.py` (its `Top`, and the kinds it
registers). The app's two kinds keep theirs: `bin/rebase/tests/test_conflictpass.py` and `tests/test_conflicts.py`,
`tests/test_checkpass.py`.
