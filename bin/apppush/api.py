"""PR Watch pushes the fixes a session staged (README.md beside it: what it takes, what it gives, the files it owns).
It hooks nothing: the threads' turn calls run() through bin/pushfixes.py, and the fix session runs fixes-staged
(bin/pushfixes.py main(), through pr-watch-ctl.sh). What it needs of the top comes in as a Top (top.py), which the top
hands over (bin/pushfixes.py PUSH_TOP)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from apppush import push, rebased, staged  # noqa: E402
from apppush.top import Top  # noqa: E402,F401

run = push.run                                         # (host, top, config, repo, number, record, now) -> True when pushed
after_rebase = rebased.after_rebase                  # (host, top, config, repo name, PR, a rebase's result, now): its staged fixes follow it
stage = staged.stage                                   # (top, config, repo name, PR, note, …): kept as staged and told to the review
USAGE = staged.__doc__                                 # fixes-staged's usage
