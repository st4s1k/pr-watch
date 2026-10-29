# thread

Each finding's thread between your Claude session and the review, kept by pr-watch: what your session says about a
finding (`pr-watch-ctl.sh reply <repo> <pr> <id> "<text>" [--diff <file>|--folder <path>]`: a diff kept beside the
text, or the folder of its fix), what the
review answers the same way, and what pr-watch tells your session by itself (a review's result, a mark set on the card,
a teammate's new comment on GitHub: bin/teamcarry.py, a failing check: bin/checksession/checktell.py, its rebase of the PR or its
skip: bin/rebasetell.py), and your session's word on
a failing check (`reply <repo> <pr> check:<name> "<text>"`: kept for the card, given to no review).
The My PRs card shows the replies under each finding, and the word under each failing check. It replaced the channels (a shared chat file): nothing to join,
nothing to watch.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.clock` (stamps).
- Nothing from the host: it hooks nothing. The top calls its api: the reply command (`bin/threadreply.py`), the carry
  (`bin/threadcarry.py`, `bin/threadreview.py`, `bin/devtell.py`), the card (`dashboard/threadcard.py`).

## What it gives

| Name | What it does |
|---|---|
| `say`, `threads`, `asks`, `waiting` | a message kept; each item's replies; a message that waits for an answer; the findings whose last word is your session's question to the review |
| `asker` | the session that sent the reply the review's answer is about: the answer goes back to it (`bin/threadsender.py`) |
| `questions` | your session's replies on some findings since the review last answered each (`bin/reviewowes.py`) |
| `due`, `given`, `claim`, `release`, `went` | what goes to each side and how far it went; one run at a time; an answer gone to the session that asked, not given again |
| `asked_again`, `ended_by_you` | when the questions a closed window of the review owed went to it again; when you ended a window that owed one (`bin/reviewowes.py`) |
| `told`, `unanswered` | the findings told to your session, and the ones it has not answered yet |
| `reviewed` | a review's new findings: an id used again drops the earlier finding's telling and answer; the replies before it wait for nothing on the new one and do not show under it |
| `anew` | a check that fails anew: the words on its earlier failure do not show under it |
| `answer`, `answers_of`, `owed`, `check_id`, `is_check` | your session's ack or not-mine per item (a finding, a check, or a teammate's comment by its label, `c14701`: answered, never owed); the items told it has not answered any way |
| `nobody`, `drop` | why nobody took your session's messages; a merged PR's threads gone |

## The file it owns

`<state_dir>/talk.json` (and its `.lock`; named before threads, kept: a pass running across an update on the
version it started on still writes it at its end):
`{"<repo>#<PR>": {"log", "given", "giving", "told", "answers", "nobody", "askedAgain", "endedByYou",
"raised"}}`, written only when it changed (the dashboard redraws when it does). A PR's threads go when it is merged
or closed.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `record.py` | talk.json: what is said, what waits, what goes to each side |
| `answers.py` | your session's ack or not-mine per item, and what it still owes |
| `tests/` | its tests on the test kit (`tests/kit.py`): seconds |
