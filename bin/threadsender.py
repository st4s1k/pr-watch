"""The review's answer goes back to the Claude session that sent the reply it answers (bin/threadreply.py keeps that
session on the reply, and on the review's answer: thread.asker()), not to the session pr-watch tells about the PR
(bin/ticketsession.py), while it runs, takes Claude Code's messages and is not the one you stopped telling. Else, or
when its send fails, the answer goes as before, with the rest (bin/threadcarry.py: plan()). To a session Auto-fix
started, it first names the PR's worktree (bin/devcheckouts.py). One that went is marked
(thread.went()): a later run does not give it again, also when the rest waits.

- split(): which answers go to which session, as a plain function; give(): their sends.
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import messenger  # noqa: E402
from reviews import api as reviews  # noqa: E402
import devcheckouts  # noqa: E402
from devsession.api import devsession  # noqa: E402
import devtell  # noqa: E402
from thread import api as thread  # noqa: E402

WHAT = "the review's answer to its reply"              # what it was told, in actions.log
FAILED = {True: "Its answer goes to the session pr-watch tells about the PR instead.",   # by whether one takes it
          False: "No other session takes it: the finding's thread on its My PRs card shows it."}


def split(to_you, found, tell, target):
    """([(a session's row, [the answers for it]), …], the rest of `to_you` in its order). found: Claude Code's
    session list (health.sessions()); tell: the PR's telling (devtell.of()); target: the row the rest goes to
    (threadcarry.tellable()), None when none."""
    rows = {one["session"]: one for one in devsession.yours(found) if one["messaging"]}
    groups, rest = {}, []
    for message in to_you:
        row = rows.get(message["for"]) if message.get("for") else None
        if row and row["session"] != (target or {}).get("session") and not devtell.stopped_for(tell, row["session"]):
            groups.setdefault(row["session"], (row, []))[1].append(message)
        else:
            rest.append(message)
    return list(groups.values()), rest


def give(config, repo_name, number, groups, text_of, taken, send=None):
    """Each session its answers in one message (text_of(answers, row): devtell.carried(), in the words that session may
    run), sent through the one door (bin/reviews/tell.py: one line in actions.log; Errors for one held or failed); the
    PR's telling stays as it is. taken: a session takes the rest (split()'s target). Returns the answers whose send
    failed: they go as before."""
    failed = []
    for row, answers in groups:
        text = devcheckouts.with_folder(config, repo_name, number, row, text_of(answers, row))
        record = {"name": row["name"], "session": row["session"], "where": row.get("cwd"), "tmux": row.get("tmux"),
                  "key": f"{repo_name} #{number}", "what": WHAT}
        status, notice = reviews.tell(config, record, text, "", reviews.TellHands(send, [row]))
        devtell.report_told(config, repo_name, number, row["name"], WHAT, status, notice, FAILED[bool(taken)], "answer",
                            logged=False)
        if status in messenger.MISSED:
            failed += answers
        else:
            thread.went(config["state_dir"], repo_name, number, answers)
    return failed
