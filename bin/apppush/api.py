"""PR Watch pushes the fixes a session staged (README.md beside it: what it takes, what it gives, the files it owns).
It hooks nothing: the threads' turn calls run() through bin/pushfixes.py, and the fix session runs fixes-staged
(staged.py, through pr-watch-ctl.sh)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import moved  # noqa: E402
from apppush import push, rebased  # noqa: E402

MODULES = ("staged",)                                  # loaded at first use (core/moved.py): staged reaches the top of bin/
__getattr__ = moved.reach(__name__, MODULES)

run = push.run                                         # (host, config, repo, number, record, now) -> True when pushed
after_rebase = rebased.after_rebase                  # (config, repo name, PR, a rebase's result, now): its staged fixes follow it


def stage(*args, **swapped):
    """The fixes kept as staged and told to the review (staged.py's stage(), which fixes-staged and the check session's
    check-staged run). Loaded here, never when the api is: it reaches the top of bin/."""
    from apppush import staged
    return staged.stage(*args, **swapped)
