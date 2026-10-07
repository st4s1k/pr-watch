"""The thread feature: each finding's thread between your session and the review, kept by pr-watch in the state folder
(README.md beside it: what it takes, what it gives, the file it owns). It hooks nothing: the reply command, the
carry and the My PRs card call these."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from thread import record  # noqa: E402

YOU, REVIEW, PR_WATCH, AGAIN = record.YOU, record.REVIEW, record.PR_WATCH, record.AGAIN
REPLY, RESULT, MARK, SETTLE, PUSH, ASKED = (record.REPLY, record.RESULT, record.MARK, record.SETTLE, record.PUSH,
                                           record.ASKED)
COMMENT = record.COMMENT
path, key_of, pr_of, read, of = record.path, record.key_of, record.pr_of, record.read, record.of
say, asks, threads, waiting = record.say, record.asks, record.threads, record.waiting   # what is said
due, given, claim, release = record.due, record.given, record.claim, record.release     # what goes to each side
told, untold, unanswered, nobody = record.told, record.untold, record.unanswered, record.nobody
seen_in, drop = record.seen_in, record.drop
