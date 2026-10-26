"""The chat reads' public face: WORDS (the words of pr-watch-ctl.sh a chat spec names in its ctl_words) and run_ctl, the
command on the app's host (bin/chatreadsctl.py gives it its GitHub reads)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chatreads import ctl  # noqa: E402

WORDS = ("code", "board", "prs", "pr-checks", "refs")  # refs is refs.py's: pr-watch-ctl.sh passes it on
run_ctl = ctl.main
