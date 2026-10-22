"""The thread feature: each finding's thread between your session and the review, kept by pr-watch in the state folder
(README.md beside it: what it takes, what it gives, the file it owns). It hooks nothing: the reply command, the
carry and the My PRs card call these."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from thread import answers, record  # noqa: E402

YOU, REVIEW, PR_WATCH, AGAIN = record.YOU, record.REVIEW, record.PR_WATCH, record.AGAIN
REPLY, RESULT, MARK, SETTLE, PUSH, ASKED = (record.REPLY, record.RESULT, record.MARK, record.SETTLE, record.PUSH,
                                           record.ASKED)
COMMENT, NUDGE, CHECK, REBASE, CLEAR = record.COMMENT, record.NUDGE, record.CHECK, record.REBASE, record.CLEAR
CHANGE = record.CHANGE
path, key_of, pr_of, read, of = record.path, record.key_of, record.pr_of, record.read, record.of
say, asks, threads, waiting = record.say, record.asks, record.threads, record.waiting   # what is said
asker, questions = record.asker, record.questions
due, given, claim, release = record.due, record.given, record.claim, record.release     # what goes to each side
went, asked_again, ended_by_you = record.went, record.asked_again, record.ended_by_you
told, untold, unanswered, nobody = record.told, record.untold, record.unanswered, record.nobody
reviewed, anew = record.reviewed, record.anew
drop = record.drop
ACK, NOT_MINE = answers.ACK, answers.NOT_MINE          # what your session answers per item
answer, answers_of, owed = answers.answer, answers.answers, answers.owed
check_id, is_check = answers.check_id, answers.is_check

# ---------- the modules moved in whole (core/moved.py): `from thread.api import replytext` ----------
from core import moved  # noqa: E402
MODULES = ("replytext",)
__getattr__ = moved.reach(__name__, MODULES)
