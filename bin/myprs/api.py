"""My PRs, a plugin (README.md beside it: what it takes, what it gives, the files it owns): your own PRs, the hints
on their cards, their private reviews and their Auto-fix. Moved in parts: here are the red line of a PR behind its
base, the checks a PR GitHub blocks never ran, the ticket's criteria of a private review, the short pass on a PR's
title and description, each PR's Auto-fix, the ids and titles of a private review's findings, and the ticket it read
with what changed in Jira since. The private review's record, its passes and the My PRs card come in the next parts;
the names their callers use here (criteria, text pass, ids and titles, ticket) leave the api when those callers move
in.

It hooks no point yet: the top calls what it gives here. The functions that need the host take it first. Each name
is typed where it is defined; tests/typecheck.py checks the types."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from myprs import autofix, behind, criteria, findingids, findingtitle, missingchecks, textpass  # noqa: E402
from myprs import ticketchange  # noqa: E402

# the red line of a PR whose branch lacks its base's head: the base's heads the read knows, what a branch lacks of
# its base (one gh try, kept per head and base head), a compare kept with the card, and the card's line
base_tips, lacks, compared, behind_main = behind.tips, behind.lacks, behind.compared, behind.behind_main
keep_compare, compare_wanted = behind.known, behind.wanted
# the checks a PR GitHub blocks never ran: those an open PR into the same base ran
missing_checks = missingchecks.missing
# the ticket's criteria in a private review: the prompt's parts, the record's table and severities, self-start's lines
CRITERIA_RULE, CRITERIA_FILE_PART = criteria.RULE, criteria.FILE_PART
criteria_record, criteria_fields, criteria_lines = criteria.recorded, criteria.finding_fields, criteria.start_lines
mark_critical, check_criteria, fetch_starts = criteria.mark_critical, criteria.check, criteria.fetch_starts
criteria_gaps = criteria.gaps                          # {ac: verdict} of the criteria partly met or missed
# the short pass on the title and description alone: its key and prompt, why self-start refuses it, its lines
TEXT_ONLY, TEXT_KIND, ONLY_TEXT = textpass.KEY, textpass.KIND, textpass.ONLY_TEXT
text_refusal, text_instead, text_lines = textpass.refusal, textpass.instead, textpass.start_lines
is_text, kept_code = textpass.is_text, textpass.kept
# Auto-fix: Enable Auto-fix, and each PR's own switch (<state_dir>/autofix.json)
auto_fix_enabled, auto_fix_on, auto_fixes, auto_fix_switch = autofix.enabled, autofix.active, autofix.read, autofix.card
put_auto_fix, drop_auto_fixes = autofix.put, autofix.drop
meet_auto_fixes, known_auto_fixes = autofix.meet, autofix.known   # a new PR's met (New PRs start with Fix on); each seen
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
