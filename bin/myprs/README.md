# myprs

Your own PRs on the My PRs page: the hints on their cards, their private reviews and their Auto-fix. It moves in
from the top in parts (the item "Move-out: my PRs into a plugin"). Here now, one job per module:

- `behind.py`: the red line of a PR whose branch lacks its base's head, and how many commits it lacks.
- `missingchecks.py`: the checks a PR GitHub blocks never ran: those an open PR into the same base ran.
- `criteria.py`: the ticket, criterion by criterion, in a private review: the prompt's parts, the record's table,
  each finding's severity.
- `textpass.py`: the short pass on a PR's title and description alone, at the head reviewed.
- `autofix.py`: Auto-fix, and each PR's own Auto-fix switch.
- `findingids.py`: the ids of a private review's findings: a new one numbers on from the highest the record has,
  open or fixed.
- `findingtitle.py`: a private review's finding's title, at most 8 words, the words its row on the card shows.
- `ticketchange.py`: the ticket a private review read and its story, as a print of their text and comments, and
  what changed in Jira since ("ABC-123 edited"): the mark that makes the review out of date and queues a recheck.
- `refschange.py`: the reference-repo files a private review read, and which of them a repo's main changed since
  ("architecture changed"): the mark that makes the review out of date and queues a short pass on the change.
- `selfcarry.py`: what becomes of a private review after a rebase of the PR: it moves to the new head with its read of
  the staged fixes (`carry()`), or keeps what the rebase did for the next pass.
- `ready.py`: when a PR of yours is ready on its head (seven points), else each point missing in a few words with
  who must act.

Still at the top, coming in the next parts: the private review's record (`bin/selfreview.py`),
its passes (`bin/selfstart.py`, `bin/selfrecheck.py`, `bin/passfound.py`, `bin/localreview.py`) and the My PRs card
(`dashboard/mine.py`). DECISIONS.md: "Auto-fix is per PR", "The first private review goes through the ticket
criterion by criterion, critical first", "An edit of only the title or description gets a short pass on the text".

## What it takes

- From the host (`core/host.py`): `github.once` (one gh try, for the red line's compare and a base's head),
  `clock()` (how long a failed compare is not asked again) and `jira` (login and call: the prints of a ticket).
- From core: `core.files` (a file written whole, under its lock), `core.log` (one line in `settings.log`, one line of
  text).
- From the thread feature's api: `key_of` (a PR's key, `"<repo>#<PR>"`).
- From the top, as an argument: the queue (`background.queue`) a refused text pass puts its review of the code in.
- From the top, as a `Top` (`top.py`; the app's is `MINE_TOP` in `bin/selfreview.py`): the host, `record_path` and `read`,
  for `selfcarry.py`'s functions, which take it first.

## What it gives

It hooks no point yet: the top calls its api. Each name is typed. The criteria, text pass, ids and titles names leave
the api when their callers (the private review's record and passes) move in.

| Name | What it gives | Who calls it |
|---|---|---|
| `Top` | what `selfcarry`'s functions take of the top: the host, `record_path`, `read`; `selfcarry` also owns `LOCALLY` (a finding's mark), `SENT` (the read of a diff your session sent) and `line_link` | `bin/selfreview.py` (`MINE_TOP`), `bin/localreview.py` |
| `base_tips(listed, branch, main)` | the heads a PR's base is known by from the read: main's, each open PR's branch | `bin/cardread.py` |
| `lacks(host, config, base, tip, head)` | what a PR's branch lacks of its base: `{"behind", "base", "pr", "tip"}`, one gh try, kept per head and base head | `bin/cardread.py` |
| `keep_compare`, `compared`, `compare_wanted` | a compare the last check kept with the card; the one to keep now; whether the card needs one | `bin/cardread.py` |
| `behind_main(pr, branch, main, …)` | the card's red line, or None | `bin/cardread.py` |
| `missing_checks(pr, listed, skip)` | the names of the checks an open PR into pr's base ran that pr never ran, while GitHub blocks pr; else `[]` | `bin/cardread.py` |
| `CRITERIA_RULE`, `CRITERIA_FILE_PART` | the prompt's rule and its findings-file part | `bin/selfreview.py`, `bin/selfrecheck.py` |
| `criteria_record`, `criteria_fields`, `mark_critical`, `check_criteria` | the record's table of criteria and where they came from (the ticket's heading, its key, its numbers, or none), a finding's severity and criterion, each gap a critical finding | `bin/selfreview.py` |
| `criteria_label`, `set_verdict`, `decision_fields` | a criterion's name after "AC", a verdict set on a record's rows, a review's decision verdicts | `bin/selfreview.py` |
| `criteria_lines`, `fetch_starts` | self-start's lines about the ticket, the fetch command's allowed starts | `bin/selfstart.py`, `bin/selfreview.py` |
| `TEXT_ONLY`, `TEXT_KIND`, `ONLY_TEXT` | the text pass's key, its prompt's parts, self-end's refusal of a finding with a file | `bin/background.py`, `bin/selfreview.py`, … |
| `text_refusal`, `text_instead(queue, …)`, `text_lines`, `is_text`, `kept_code` | why self-start refuses a text pass, the review put in line instead, its lines, the findings it keeps | `bin/selfstart.py`, `bin/selfreview.py` |
| `auto_fix_enabled(config)` | Auto-fix (`auto_fix.on`), on unless turned off | `bin/threadhint.py`, the My PRs cards |
| `auto_fix_on`, `auto_fixes`, `auto_fix_switch` | a PR's Auto-fix on, the PRs whose Auto-fix is on, the card's switch | `bin/devtell.py`, `bin/threadcarry.py`, `dashboard/minethread.py`, … |
| `put_auto_fix`, `drop_auto_fixes` | a PR's switch set (a `settings.log` line), the switches of PRs merged or closed gone | `dashboard/minethread.py`, `bin/threadcarry.py` |
| `meet_auto_fixes(config, prs, full)`, `known_auto_fixes` | each open PR of yours not seen before kept, its Auto-fix on when its `<repo>#<PR>` is in `full` (its ticket is Fully automatic); every PR seen, on or off; `meet_auto_fixes` returns the keys of the new ones | `bin/threadcarry.py` |
| `ready(facts, record, main, stack, who)` | `{"ready", "approval", "missing": [{"point", "kind", "say", "owner", "act"}]}`: ready when the review, comments, criteria, waits, checks and your calls leave nothing; a point a session owns names that session; a point that is yours has `"act"`, what you do | `dashboard/mine.py` |
| `last_id(record)` | the highest number of a record's finding ids, open or fixed (`f2`: 2; none: 0) | `bin/selfreview.py`, `bin/localreview.py` |
| `TITLE_FILE_PART`, `title_fields(item, before)` | the findings file's part on a finding's title; the title the record keeps (none given: the earlier one's) | `bin/selfreview.py` |
| `ticket_prints(host, site, keys)`, `ticket_snapshot(host, site, key, at)` | the print of each ticket (its text, its comments), one Jira search per 100 (a key gone: each alone); the record's print of a ticket and its story, or None | `bin/selfticket.py`, `bin/selfstart.py` |
| `ticket_changes(read, now)` | what changed since the print: `"ABC-123 edited, ABC-100 new comment"`, or `""` | `bin/selfticket.py` |
| `ticket_marked`, `ticket_words`, `ticket_unqueued`, `ticket_spent`, `reads_ticket`, `ticket_fields` | the review out of date for its ticket; the card's words; no recheck queued for the mark yet; its recheck ended with no new print (one more); a pass that reads the ticket; the record's print and mark after a pass | `bin/selfreview.py`, `bin/selfnews.py`, `dashboard/mine.py`, `bin/selfstart.py` |
| `TICKET_CHANGED`, `TICKET_READ`, `TICKET_REREAD`, `TICKET_CHANGED_LINE` | the record's mark and print, the start file's read again, self-start's line | `bin/selfticket.py`, `bin/selfreview.py`, `bin/selfstart.py` |
| `refs_changes(read, tips, changed)`, `refs_say(repos)` | the repos with a read file changed since its commit (`changed` is `refs.changed` on the config); their words, each by its own name: `"architecture changed, platform changed"` | `bin/selfrefs.py` |
| `refs_marked`, `refs_words`, `refs_repos`, `refs_unqueued`, `refs_spent`, `refs_fields`, `refs_commands`, `changed_words` | the review out of date for a reference repo; the card's words; the mark's repos; no short pass queued for the mark yet; a pass ended that did not check it (one more); the record's reads and mark after a pass; `refs.py diff` for each repo and commit read, over the read files that changed; the ticket's words and the repos' together | `bin/selfreview.py`, `bin/selfnews.py`, `bin/selfstart.py`, `dashboard/mine.py` |
| `REFS_CHANGED`, `REFS_READ`, `REFS_ONLY`, `REFS_TO`, `REFS_LINE`, `REFS_ALSO` | the record's mark and reads, the start file's short pass and its repos, self-start's lines | `bin/selfrefs.py`, `bin/selfreview.py`, `bin/selfstart.py` |

## The files it owns

- `<state_dir>/autofix.json`: `{"<repo>#<PR>": true or false}`, each PR of yours seen and its Auto-fix (false, turned
  off, stays off), and `"met": true` once the first check met your PRs (those open then are not new).

It writes one line per flip of a PR's Auto-fix in `<state_dir>/settings.log` (the Activity panel's), a file it shares
with the settings.

## Its tests

`tests/` in this folder, on the test kit or plain functions: seconds, no install, no Chrome. `test_api.py` checks the
contract: the names above, each typed, and pyright finds no fault in the modules (`tests/typecheck.py`, on this Mac
only). The top's parts that use it keep their tests: `tests/test_selfcriteria.py`, `tests/test_sessions.py`, … .
