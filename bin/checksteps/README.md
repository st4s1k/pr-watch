# checksteps

The four steps of each check and what each did, in one state file the header's panel draws: Read GitHub, Write the
cards, Act on each PR, Read Jira (the order the check runs them in). Five modules, one job each: `steps.py` (the file),
`changes.py` (what changed on each PR), `reads.py` (each repo's time and calls), `acts.py` (what each switch did or
waits for), `api.py` (what it gives).
DECISIONS.md: "The header's status opens the check's steps".

## What it takes

- From the host (`core/host.py`): `jira` (is a login saved), and the point `check` it hooks.
- From core: `core.files` (the file written whole, under a lock), `core.clock` (stamps), `core.jira` (the site).
- From other features' api: `rebase.results`, `automerge.records`, `fixpush.read`: the records the act step reads.

## What it gives

| Name | What it gives | Who calls it |
|---|---|---|
| `begin(state_dir, at)` | a check starts; the one before is kept as "last" | `bin/stepsrun.py` |
| `advance(state_dir, key, at, summary, lines, state, prs, extra)` | the running step ends with its seconds, `key` starts; `extra` is kept on the step | `bin/stepsrun.py` |
| `read_words(cards, errors, calls, spans)` | what the read of GitHub gave: a line per repo, amber for one that failed, and each repo's time with its gh calls (`reads.py`) | `bin/stepsrun.py` |
| `changed(before, after, news)` | each PR's line of what changed since the last check | `bin/stepsrun.py` |
| `acted(host, config, state_dir, at, listing)` | the act step ends with one line per switch | `bin/stepsrun.py` |
| `jira_done(state_dir, claimed, kept, ended)` | the Jira read of that check is over | `bin/ticketread.py` |
| `shown(state_dir, now)` | the file for the page: this check and the last | `dashboard/server.py` |
| `register(host)` | hooks `check`: the steps end, the Jira row settles | `bin/prwatch.py` |

## The files it owns

- `<state_dir>/check-steps.json`: `{"startedAt", "endedAt", "steps": [{"key", "name", "state", "startedAt", "seconds",
  "summary", "lines": [{"text", "amber"}]}] (Read GitHub's also "atOnce" and "repos": [{"name", "start", "end", "error",
  "slow", "calls": [{"name", "start", "end", "tries", "slow"}]}], one per repo, its calls merged by name), "prs": [{"repo", "number", "said": [{"text", "amber"}]}], "last": the
  check before}`. A Jira row still running two minutes after the check's end reads "kept the last read": its read was
  not due.

## Its tests

`tests/` in this folder, on the test kit: seconds. `test_api.py` checks the contract and pyright. The watcher's own
write: `tests/test_watcher.py`; the panel: `tests/test_pages.py`.
