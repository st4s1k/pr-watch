# failingchecks

A failing check gets a short pass that investigates it and suggests a fix (`bin/checkpass.py`). This feature keeps
what each pass found, per PR and check, and says how it reads on GitHub: one fold per failing check, its line the
fold's summary (`&nbsp;❌&nbsp;&nbsp;<b>test</b> (required) — the verdict`, a `<br>` right after it, none at its end),
under "**Failing checks at `abc1234`**", as a section of the PR's triage note or, while it has none, a comment of its
own. Only checks GitHub requires, that fail now and that a pass read at the PR's head show; the section goes with
the last one. One not required gets no pass (`required`).

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.log` (`one_line`).
- Nothing from the host: it hooks nothing. The top calls its api: the watcher's look, the pass's commands and the
  triage note's section (`bin/checkpass.py`, `bin/failingchecks/checkread.py`, through `bin/shortpasses/`), end-pass's note
  (`bin/watch-prs.py`) and the My PRs card (`dashboard/mine.py` through `checkpass.card`).

## What it gives

| Name | What it does |
|---|---|
| `read`, `of`, `change`, `forget` | a repo's file, one PR's record, a record changed (only the keys given), closed PRs' records gone |
| `due`, `marked`, `anew`, `latest` | the failing checks no pass was queued for at this head (your PR: also one that failed again since, a new attempt or run), and the record once they are in line |
| `required` | the failing checks GitHub requires: only they get a pass and show |
| `shown`, `block` | the checks to show (failing now, read at this head) and the section as it should read on GitHub |
| `into`, `has_section` | a triage note with its section put in, replaced or taken out, the rest as written |
| `comment`, `is_comment` | the comment of its own, and how it is found again |
| `read_findings`, `parse_findings`, `FILE_NAME` | the pass's file: a `## <check>` per check, its `Verdict:` line, the details |
| `dodges` | your PR's red required check whose verdict says only re-run or not this PR, with no fix named |
| `LOOK` | the key of a repo's first look |

## The file it owns

`<state_dir>/failing-checks/<repo>.json` (and its `.lock`): `{"_look": {"at"}, "<PR>": {"head", "author", "mine",
"failing": [{name, required, url, at}], "queued": [names], "tried": {name: at}, "reading": {head, names, failed},
"found": {name: {verdict, details, failingTest, head, at, failed}}, "posted": {where: "note" | "comment", id, block}}}`. The
watcher's look writes what it reads (head, failing, queued, tried: the failure each pass was queued for),
checks-start the reading, checks-end what was found, the publishing where the section is. A
PR's record goes when it is merged or closed.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `record.py` | the file: each PR's failing checks, what was queued, read and posted; what shows |
| `words.py` | how it reads on GitHub: the fold, the section, the comment of its own |
| `findings.py` | the pass's file, read and checked (your PR's red required check: its verdict names the fix) |
