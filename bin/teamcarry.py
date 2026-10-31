"""With a PR's Auto-fix on (bin/myprs/), each teammate's comment on it not told yet (bin/teamcomments/: in a thread
still open, not yours, not answered by you, not marked on the card) goes to your side of its threads (bin/thread/), as
a finding's news does; bin/threadcarry.py then carries it to the session on the PR's ticket in bin/devtell.py's words.
Each comment is told once, once a session can take it (until then it waits, also for one you open later; with nobody
on the ticket for 10 min, Auto-fix starts one for it: bin/takeover.py); Auto-fix off tells nothing, and turned on later
tells what is still open. A comment your session said fixed goes to the review as "fixed locally" (ask_review()),
once per head the review is at, with the folder or the diff its word named: the review reads only that
(bin/localreview.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from myprs import api as myprs  # noqa: E402
import closedpr  # noqa: E402
import devhands  # noqa: E402
import devtell  # noqa: E402
import selfreview  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402


READ_IT = ("fixed locally {label}, {by}'s comment on GitHub {where} (not one of your findings): {why}. It is "
           "staged with the rest: read the local work again before the push.")


def ask_review(config, repo_name, number, now):
    """Each comment your session said fixed on the head the PR's private review is at, the review not asked yet at
    that head: told to the review as "fixed locally", with the folder or the diff its word named, so it reads that
    local work before your session pushes it (a word said while the review was behind waits for it to reach that
    head). Returns how many."""
    review, key = selfreview.read(config, repo_name, number) or {}, thread.key_of(repo_name, number)
    asks = teamcomments.unasked(config["state_dir"], repo_name, number, review.get("head")) if review else []
    for found, word in asks:
        thread.say(config["state_dir"], repo_name, number, thread.YOU, thread.REVIEW, [], READ_IT.format(
            label=teamcomments.label(found), by=found.get("by"), where=teamcomments.where_is(found),
            why=word.get("why") or "fixed"), now, who=devtell.who(config, repo_name, number),
            diff=word.get("diff") or "", folder=word.get("folder") or "")
        teamcomments.asked(config["state_dir"], key, found["id"], review["head"])
    return len(asks)


def due(config, now, ready):
    """The carry's turn (threadcarry.due()): the comments to tell, said to your side, for each PR whose session can
    take them now (ready(repo name, number): threadcarry's). Returns how many."""
    said, fixing = 0, myprs.auto_fixes(config)
    for key in sorted(fixing):
        repo_name, number = thread.pr_of(key)
        if repo_name is None or not myprs.auto_fix_on(config, repo_name, number, fixing):
            continue
        gone = []                                          # GitHub's word on the PR, read once, at its first comment
        for found in teamcomments.take(config["state_dir"], repo_name, number,
                                       lambda: ready(repo_name, number)):
            gone = gone or [closedpr.state(devhands.watched(config, repo_name), number)]
            who, text = devtell.comment(found, gone[0])
            thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [], text, now,
                       kind=thread.COMMENT, who=who)
            said += 1
        ask_review(config, repo_name, number, now)        # a fix said while the review was behind: read it now
    return said
