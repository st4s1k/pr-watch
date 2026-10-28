"""PR Watch pushes the fixes a session staged (README.md beside it: what it takes, what it gives, the files it owns).
It hooks nothing: the threads' turn calls run() through bin/pushfixes.py, and the fix session runs fixes-staged
(staged.py, through pr-watch-ctl.sh)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from apppush import push, rebased  # noqa: E402

run = push.run                                         # (host, config, repo, number, record, now) -> True when pushed
after_rebase = rebased.after_rebase                  # (config, repo name, PR, a rebase's result, now): its staged fixes follow it
