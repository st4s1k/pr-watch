"""The short passes, a plugin (README.md beside it: what it takes, what it gives): the frame each kind of short pass
runs in. A short pass is a short session on a PR that does one job and posts no review; each kind registers in one
table (shortpass.py), and its own pass stays with its feature. Here: the table, the kinds' commands as watch-prs.py
runs them (shortcommands.py), a short pass decided as an event (shortevent.py) and the looks, a step of the watcher's
check (shortlooks.py).

It hooks no point: the top calls what it gives here, and gives what it takes of the top as a Top (top.py; the app's:
bin/shorttop.py). Each name it gives is typed where it is defined; tests/typecheck.py checks the types."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from shortpasses import shortcommands, shortevent, shortlooks, shortpass  # noqa: E402
from shortpasses.top import Top  # noqa: E402,F401  (what the top's parts must be: bin/shorttop.py, a test's own)

# the kinds' table: a kind registered by the key that carries its data, its module loaded only when used
register_kind, kinds, listed, kind, module, noun, nouns = (shortpass.register, shortpass.kinds, shortpass.listed,
                                                           shortpass.kind, shortpass.module, shortpass.noun,
                                                           shortpass.nouns)
# a short pass in line and on a card: its data under its key, its drop, the card's keys; its launch's refusals
slot, taken, data, queued, launch_flags, folder_flags = (
    shortpass.slot, shortpass.taken, shortpass.data, shortpass.queued, shortpass.launch_flags, shortpass.folder_flags)
# the kinds' commands, as watch-prs.py runs them: run_command(top, config, action, args, pr_args, session_arg)
command_of, run_command = shortcommands.command_of, shortcommands.main
# a short pass decided as an event: decide(top, config, repo, pr, setting, noun, background_on, queue, data)
wanted, decide = shortevent.wanted, shortevent.decide
# the looks, a step of the watcher's check: run_looks(host, top, config, reads, background_on, ran_ok, full_list, …)
run_looks = shortlooks.run
TABLE = shortpass.TABLE                                # the kinds of short pass, by key: a test adds its own
