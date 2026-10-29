"""The settle feature: the review and your session settle each finding of your PR's private review together, the
better fix wins, and what they cannot agree on in 3 rounds goes to you (README.md beside it: what it takes, what it
gives, the file it owns). It hooks nothing: the review's command, the findings file's check and the My PRs card call
these."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from settle import bestfix, findstates, record, words  # noqa: E402

AGREED, NOT_A_PROBLEM, LEFT, YOUR_CALL = record.AGREED, record.NOT_A_PROBLEM, record.LEFT, record.YOUR_CALL
VERDICTS = record.VERDICTS
PICKS = {f"pick:{side}": side for side in record.SIDES}   # the card's box: the review's fix or your session's
read, of, settle, pick, reviewed, drop, known = (record.read, record.of, record.record, record.pick,
                                                 record.reviewed, record.drop, record.known)
card, quiet, calls, rules, work = words.card, words.quiet, words.calls, words.rules, words.work   # what each side hears
FINDING_STATES = findstates.FINDING                    # a finding's state table
asked, closed = findstates.asked, findstates.closed    # your session asking the review about a finding, the review closing it
FIX_RULE, fix_problem, fix_fields = bestfix.RULE, bestfix.problem, bestfix.fields   # the review's best fix
