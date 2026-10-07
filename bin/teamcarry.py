"""With a PR's Auto-fix on (bin/autofix.py), each teammate's comment on it not told yet (bin/teamcomments/: in a thread
still open, not yours, not answered by you, not marked on the card) goes to your side of its threads (bin/thread/), as
a finding's news does; bin/threadcarry.py then carries it to the session on the PR's ticket in bin/devtell.py's words.
Each comment is told once, once a session can take it (until then it waits, also for one you open later; Auto-fix
starts none for comments alone); Auto-fix off tells nothing, and turned on later tells what is still open."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import autofix  # noqa: E402
import devtell  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402


def due(config, now, ready):
    """The carry's turn (threadcarry.due()): the comments to tell, said to your side, for each PR whose session can
    take them now (ready(repo name, number): threadcarry's). Returns how many."""
    said, fixing = 0, autofix.read(config)
    for key in sorted(fixing):
        repo_name, number = thread.pr_of(key)
        if repo_name is None or not autofix.active(config, repo_name, number, fixing):
            continue
        for found in teamcomments.take(config["state_dir"], repo_name, number,
                                       lambda: ready(repo_name, number)):
            who, text = devtell.comment(found)
            thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [], text, now,
                       kind=thread.COMMENT, who=who)
            said += 1
    return said
