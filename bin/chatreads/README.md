# chatreads

The reading words of a chat's session. The New ticket chat has no Grep or Glob tool (this Claude Code has neither) and
no free Bash, so each read is a word of `pr-watch-ctl.sh`, named in the chat spec's `ctl_words` so
the guard allows only those. Every word only reads: nothing here writes to Jira, GitHub or a work tree.

## What it takes

- From the host (`core/host.py`): `config()` (the repos, `jira_site`, `jira_team`, the state folder), `jira` (`login`,
  `call`: `core/jira.py`, `core/fakes.py`'s Jira in tests).
- From `refs.api`: `fetch_one`, the fetch of one folder that moves only origin's main.
- From the top, as `reads` (`bin/chatreadsctl.py`): GitHub, `open_prs(repo)`, `pr(repo, number)` and
  `failing(repo, number)` (the watcher's `open_prs` and `checks_of`); and Jira, `issues(host, site, jql)`,
  `project(config)` and `quoted(words)` (My tickets' search, the team's project key and its JQL quoting).

## What it gives

| Hook point | What it does |
|---|---|
| none | it gives words to chat specs, not a hook point |

`api.py` gives `WORDS` (what a spec adds to its `ctl_words`) and `run_ctl(host, argv, reads)`. A rule of a session's list
is `<word> *`, so a bare word is not allowed: the session says `board open` and `prs all`.

| Word | What it prints |
|---|---|
| `code <repo> <pattern> [-- <path>...]` | `git grep` at origin's main of a watched repo, fetched first, never its work tree: `<repo>:<path>:<line>:<text>`, cut at 300 lines |
| `code <repo> show <path>` | one file there |
| `board [open]` | the open tickets of the team's Jira project (else yours): `KEY · summary · state · assignee` |
| `board <words>` | tickets with those words (JQL `text ~`), done ones too, to find a duplicate |
| `prs [all\|<repo>]` | the open PRs: `repo #number · title · author · branch` |
| `pr-checks <repo> <number>` | that PR's line, then its failing checks (required first) |
| `refs ...` | `bin/refs.py`'s words (`sync`, `status`, `ls`, `show`, `grep`, `diff`, `permalink`) |

A repo is a watched repo's short name or `owner/name`; a path stays inside the repo (no `..`, no leading `-`, `:` or `/`);
a PR number is digits. Exit 2 for words that are none of these, exit 1 for what git, GitHub or Jira answered badly and for a search with no match.
A file that is binary is not shown; a read may take 120 s (PR Watch's own clone fetches each file it reads).

## Files

| File | Job |
|---|---|
| `api.py` | `WORDS`, `run_ctl` |
| `ctl.py` | the table of words and the exit codes |
| `code.py` | `code`: the folder, the fetch, the grep and the file |
| `board.py` | `board`: the JQL and the rows |
| `prs.py` | `prs` and `pr-checks` |
| `repos.py` | which watched repo a word names |
| `tests/` | its tests: a fake Jira and gh, a temp git repo with a local remote |
