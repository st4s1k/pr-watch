"""What the review owes your session, and that it is never left unanswered: your session's questions about findings
open now that the review has not answered (thread.waiting(); the answer clock's own, bin/answerclock.py).

- A review's window that owes one does not close at stay_open_minutes (bin/sessionend.py): it stays until it answers,
  or the finding is marked.
- A pass that starts owing one (its start closed the window that had it) gets it in its start lines, to answer first
  (start_lines()); not one a reopened window still running has had: that window answers it.
- A window that ended owing one (Claude Code quit, the Mac slept) gets it again at the threads' next turn
  (bin/threadcarry.py): its session reopened with its memory, never left for your session's next message
  (unheard()); at most once per AGAIN, so a session that keeps dying is not started every minute. One you ended
  (End session, Stop, End it) owes nothing it was asked before (left()); an Update, a Shut down or the app's Quit
  is no choice of yours.

Why: the maintainer (2026-10-08), on a PR whose review window closed after its 30 min with your session's answer
owed, and nobody moved for 2 h: "I see yellow and red, and I don't see anybody fixing it", then "yes" to this.
"""
import os
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import tmux  # noqa: E402
import owners  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
from thread import api as thread  # noqa: E402

AGAIN = timedelta(minutes=10)                          # a reopen for the same questions: not sooner
NOT_YOURS = ("Update", "Shut down", "Quit", "the uninstall")   # ends no press of yours chose (background.end()'s by)
FIRST = "\n\nBefore you start the pass, answer what a window of this review that closed owes your session: {text}"


def owed(config, repo_name, number, entry=None):
    """{finding id: since when}: your session's questions on findings open now that the review has not answered, but
    those asked before you ended a window of the review (left()). entry: the PR's threads, when read already."""
    entry = thread.of(config["state_dir"], repo_name, number) if entry is None else entry
    ended = str(entry.get("endedByYou") or "")
    waits = {one: at for one, at in thread.waiting(entry).items() if at > ended}
    if not waits:                                         # most turns: no other file read
        return {}
    still = owners.open_now(config, repo_name, number)
    return {one: at for one, at in waits.items() if one in still}


def had(config, repo_name, number, entry):
    """Your session's messages behind owed() that a window of the review had already (given), oldest first: the ones
    not given yet go the usual way (bin/threadcarry.py)."""
    ids = owed(config, repo_name, number, entry)
    return thread.questions(entry, ids, (entry.get("given") or {}).get(thread.REVIEW, 0)) if ids else []


def start_lines(config, repo_name, number):
    """The end of a private pass's start lines: the questions it owes, to answer first; "" when none. Those a reopened
    window still running was opened with (to answer your session, after they were asked) stay its own."""
    import background                                     # here, not at the top: background imports this module
    import threadreview                                   # and so does this one, through background
    messages = had(config, repo_name, number, thread.of(config["state_dir"], repo_name, number))
    name = reviews.reopened_name(repo_name, number)
    record = background.load(background.home(config, "reopened.json"), {}).get(name)
    if messages and isinstance(record, dict) and record.get("thread") and tmux.alive(name):
        messages = [message for message in messages if message["at"] > str(record.get("openedAt") or "")]
    return FIRST.format(text=threadreview.text_of(config, repo_name, number, messages)) if messages else ""


def unheard(config, repo_name, number, entry, now):
    """had(), when no window of the review takes a message (threadreview.window()) and they did not go again in the
    last AGAIN: they go again (bin/threadcarry.py); else []."""
    import threadreview                                   # here, not at the top: it imports background, which
    again = entry.get("askedAgain")                       # imports this module
    if again and now < prwatch.parse_stamp(again) + AGAIN:
        return []
    messages = had(config, repo_name, number, entry)
    return messages if messages and not threadreview.window(config, repo_name, number) else []


def left(config, repo_name, number, by, now=None):
    """You ended the PR's review window (End session, Stop, End it; by: from where): what it owed then is not asked
    again (unheard()). An Update or Shut down (NOT_YOURS) is no choice of yours: it is."""
    if by not in NOT_YOURS and thread.waiting(thread.of(config["state_dir"], repo_name, number)):
        thread.ended_by_you(config["state_dir"], repo_name, number, now or prwatch.clock())
