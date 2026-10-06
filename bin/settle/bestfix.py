"""The review's best fix: each finding's "fix" is checked to close the problem; a fix that only narrows it is never
offered as the fix, and a fallback ("name it in the CHANGELOG", "out of scope") only beside the full fix, saying what
it leaves open. The findings file's words (bin/selfreview.py FINDINGS_FILE) and self-end's check (merge())."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

RULE = (' "fix" is your best fix, checked to close the problem: its other instances, transactions at the same moment, '
        'retries, ordering, the ticket\'s own promise. One that only narrows it is not the fix ("closes": false, '
        'which self-end refuses): a smaller fix or a fallback ("name it in the CHANGELOG", "out of scope") goes only '
        'in "fallback", beside the full fix, with "stays": what it leaves open.')
NARROWS = ('a fix that only narrows the problem is not the fix: write the one that closes it in "fix" (a smaller one '
           'may go in "fallback", with what it leaves open in "stays")')
NO_STAYS = 'a "fallback" needs "stays": what it leaves open'
ALONE = 'a "fallback" goes only beside the full fix: write that in "fix"'


def text(value, limit):
    return str(value or "").strip()[:limit]


def problem(item):
    """Why a finding of the findings file breaks the rule, or "" when it keeps it."""
    fallback = text(item.get("fallback"), 4000)
    if item.get("closes") is False:
        return NARROWS
    if fallback and not text(item.get("fix"), 4000):
        return ALONE
    if fallback and not text(item.get("stays"), 300):
        return NO_STAYS
    return ""


def fields(item):
    """The fallback a finding offers beside its fix, as the record keeps it: {"fallback", "stays"}, or {}."""
    fallback = text(item.get("fallback"), 4000)
    return {"fallback": fallback, "stays": " ".join(text(item.get("stays"), 300).split())} if fallback else {}
