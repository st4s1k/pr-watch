"""Rebase now's run, in a process of its own: a press of Rebase now or Rebase all behind starts it (bin/rebase/now.py),
one PR after another (bin/rebase/: run_now()).

    rebasenow.py <repo>#<pr> ...
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import background  # noqa: E402
import fixmove  # noqa: E402
import prwatch  # noqa: E402
import rebasetell  # noqa: E402
from myprs.api import selfcarry  # noqa: E402
import stackhand  # noqa: E402
from rebase import api as rebase  # noqa: E402


def main():
    config = prwatch.load()
    rebase.run_now(prwatch.HOST, config, sys.argv[1:], lambda: background.listing(config)["sessions"],
                   selfcarry.review_after_rebase)


if __name__ == "__main__":
    fixmove.register(prwatch.HOST)                     # first: the fix session's worktree follows a push
    rebasetell.register(prwatch.HOST)                  # each push or skip: one line to the PR's ticket's session
    stackhand.register(prwatch.HOST)                   # a stacked move's conflict: a change for the PR's session
    main()
