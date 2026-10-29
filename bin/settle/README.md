# settle

The review and your Claude session settle each finding of your PR's private review together. The review offers its
best fix, checked to close the problem; your session takes it or answers with a better one or with evidence; the
better fix wins, whoever proposed it. Each round must bring something new: a repeated position, or 3 rounds with no
agreement, go to you with both positions. What both agree is built, tested and staged by your session, and the review
marks it fixed once it read the staged change. The My PRs card shows each finding's state and, on its first line,
what is left for you.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.clock` (stamps). From the thread feature's
  api: `key_of` (one key per PR, as talk.json's).
- Nothing from the host: it hooks nothing. The top calls its api: the review's command (`bin/settlefinding.py`),
  the findings file's check (`bin/selfreview.py`), the marks (`bin/selfmark.py`), the card (`dashboard/mine.py`,
  `dashboard/threadcard.py`), the review's rules (`bin/threadreview.py`), a push of the work read before it (the
  findings gone to you need no answer from the review: `bin/localreview.py`).

## What it gives

| Name | What it does |
|---|---|
| `FINDING_STATES`, `asked(state_dir, repo, number, ids)` | a finding's state table, and your session asking the review about findings (one line of state-machine.log each) | `bin/statesctl.py`, `bin/threadreview.py` |
| `closed(state_dir, repo, number, ids, mark, by_hand)` | findings the review closed (a mark, the push with their fix, a pass that no longer finds them) leave asked or debating in the state log at once; a mark taken off, or a finding never asked, logs nothing |
| `settle`, `pick`, `of`, `reviewed`, `known`, `drop` | the review's verdict on a round; your pick on the card for a finding gone to you (final); one PR's debates; a new review keeps only those of the findings it still has; the PRs with a debate or an open finding; a merged PR's debates gone and its open findings ended |
| `card`, `quiet`, `calls` | the card's line per finding and its top line; the findings nobody waits on; the ones gone to you |
| `rules`, `FIX_RULE`, `fix_problem`, `fix_fields` | the review's words for a debate; the best fix rule, its check and the fallback it keeps |
| `VERDICTS`, `PICKS` | agreed, not a problem, left as is, round, repeated; the card's two picks |

## The file it owns

`<state_dir>/settle.json` (and its `.lock`): `{"<repo>#<PR>": {"<finding id>": {"state", "round", "fix", "why",
"review", "session", "said", "by", "at"}}}`, written by a verdict, a pick or a new review. A finding's debate goes
when a new review no longer has it (or finds again one fixed locally); a PR's debates go when it is merged or closed.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `record.py` | settle.json: each finding's debate, its rounds, the agreed fix, the positions when it goes to you |
| `words.py` | what the card says about each debate, and the review's rules |
| `bestfix.py` | the best fix rule: the words of the findings file, and self-end's check |
| `tests/` | its tests on the test kit (`tests/kit.py`): seconds |
