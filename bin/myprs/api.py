"""My PRs, a plugin (README.md beside it: what it takes, what it gives, the files it owns): your own PRs, the hints
on their cards, their private reviews and their Auto-fix. Moved in parts: here are the red line of a PR behind its
base, the checks a PR GitHub blocks never ran, the ticket's criteria of a private review, the short pass on a PR's
title and description, each PR's Auto-fix, the ids and titles of a private review's findings, the ticket it read
with what changed in Jira since, and the reference-repo files it read with what changed in them. The private
review's record, its passes and the My PRs card come in the next parts; the names their callers use here (criteria,
text pass, ids and titles, ticket, reference repos) leave the api when those callers move in.

It hooks no point yet: the top calls what it gives here. The functions that need the host take it first; those of
selfcarry take the top (Top) first. Each name
is typed where it is defined; tests/typecheck.py checks the types."""
import sys
import typing

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from myprs import autofix, behind, criteria, findingids, findingtitle, missingchecks, textpass  # noqa: E402
from myprs import decisioncheck, ready as readiness, refschange, ticketchange, top  # noqa: E402

Top = top.Top                                          # what selfcarry's functions take of the top (top.py)

# the red line of a PR whose branch lacks its base's head: the base's heads the read knows, what a branch lacks of
# its base (one gh try, kept per head and base head), a compare kept with the card, and the card's line
base_tips, lacks, compared, behind_main = behind.tips, behind.lacks, behind.compared, behind.behind_main
keep_compare, compare_wanted = behind.known, behind.wanted
# the checks a PR GitHub blocks never ran: those an open PR into the same base ran
missing_checks = missingchecks.missing
# the ticket's criteria in a private review: the prompt's parts, the record's table and severities, self-start's lines
CRITERIA_RULE, CRITERIA_FILE_PART = criteria.RULE, criteria.FILE_PART
criteria_record, criteria_fields, criteria_lines = criteria.recorded, criteria.finding_fields, criteria.start_lines
criteria_label = criteria.label                        # a criterion's name after "AC": "AC 3" and "3" are "3"
mark_critical, check_criteria, fetch_starts = criteria.mark_critical, criteria.check, criteria.fetch_starts
VERDICTS, set_verdict = criteria.VERDICTS, criteria.set_verdict   # a criterion's verdicts, and one set on a record's rows
criteria_gaps = criteria.gaps                          # {ac: verdict} of the criteria partly met or missed
# the short pass on the title and description alone: its key and prompt, why self-start refuses it, its lines
TEXT_ONLY, TEXT_KIND, ONLY_TEXT = textpass.KEY, textpass.KIND, textpass.ONLY_TEXT
text_refusal, text_instead, text_lines = textpass.refusal, textpass.instead, textpass.start_lines
is_text, kept_code = textpass.is_text, textpass.kept
# Auto-fix: Auto-fix, and each PR's own switch (<state_dir>/autofix.json)
auto_fix_enabled, auto_fix_on, auto_fixes, auto_fix_switch = autofix.enabled, autofix.active, autofix.read, autofix.card
put_auto_fix, drop_auto_fixes = autofix.put, autofix.drop
FULLY_AUTOMATIC = autofix.NEW                          # who turns a PR's Auto-fix on for a Fully automatic ticket
# a new PR's met (on when its ticket is Fully automatic); each PR seen
meet_auto_fixes, known_auto_fixes = autofix.meet, autofix.known
# whether a PR of yours is ready on its head (seven points): each point missing, in a few words, with who must act
ready = readiness.of
decision_fields = decisioncheck.fields                 # a review's decision verdicts, kept and carried between passes
# a private review's finding ids: the highest number its record has, open or fixed; a new one numbers on from it
last_id = findingids.last_id
# a private review's finding's title: the findings file's part, and the title the record keeps (at most 8 words)
TITLE_FILE_PART, title_fields = findingtitle.FILE_PART, findingtitle.fields
# the ticket a private review read and what changed in Jira since: its prints, the record's print, the change's words,
# the mark (on the card, queued once), whether a pass reads the ticket, the record's fields after a pass, and
# self-start's line under a change
ticket_prints, ticket_snapshot, ticket_changes = ticketchange.prints, ticketchange.snapshot, ticketchange.changes
ticket_marked, ticket_words, ticket_unqueued = ticketchange.marked, ticketchange.words, ticketchange.unqueued
ticket_spent = ticketchange.spent                      # a recheck under the mark ended with no new print
reads_ticket, ticket_fields = ticketchange.reads, ticketchange.fields
TICKET_CHANGED, TICKET_READ, TICKET_REREAD = ticketchange.KEY, ticketchange.READ, ticketchange.REREAD
TICKET_CHANGED_LINE = ticketchange.CHANGED_LINE
# the reference-repo files a private review read and what changed in them since: the repos with a read file changed,
# the change's words, the mark (on the card, queued once, spent), the record's reads after a pass, self-start's lines
refs_changes, refs_words, refs_marked = refschange.changes, refschange.words, refschange.marked
refs_repos = refschange.repos
refs_unqueued, refs_spent, refs_fields = refschange.unqueued, refschange.spent, refschange.fields
refs_say, refs_commands = refschange.say_of, refschange.commands
REFS_CHANGED, REFS_READ, REFS_ONLY, REFS_TO = refschange.KEY, refschange.READ, refschange.ONLY, refschange.TO
REFS_LINE, REFS_ALSO = refschange.LINE, refschange.ALSO


def changed_words(record: typing.Optional[typing.Dict[str, typing.Any]]) -> typing.Optional[str]:
    """What changed since the review, for the card: the ticket's words and the reference repos' ("ABC-123 edited,
    architecture changed"), or None."""
    said = [one for one in (ticketchange.words(record), refschange.words(record)) if one]
    return ", ".join(said) or None

# ---------- the modules moved in whole (core/moved.py): `from myprs.api import difflines` ----------
from core import moved  # noqa: E402
MODULES = ("difflines", "findingwords", "interdiff", "selfcarry")
__getattr__ = moved.reach(__name__, MODULES)
