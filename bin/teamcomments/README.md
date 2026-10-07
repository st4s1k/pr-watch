# teamcomments

A teammate's open comment on a PR of yours shows on its My PRs card as a finding of its own group, "From reviewers":
"from <login>", its path:line (a link to the thread on GitHub), its comments (the last 3, older folded), "outdated"
when GitHub says so, Copy as prompt and a status menu that marks it here only. Your reply last: "answered, waits for
<login>", muted, not counted. Resolved on GitHub: it leaves the card (within 10 min). A change request turns the card
amber, "Changes requested by <login>", until that reviewer approves or dismisses. With the PR's Auto-fix on, each new
comment goes to the session on the PR's ticket once one can take it (`bin/teamcarry.py`). pr-watch never answers or
resolves a teammate's comment on GitHub.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.clock` (stamps), `core.github`
  (`failure_kind`), `core.log` (`one_line`), `core.reviewbody` (a pr-review lock or the old guard's hold is no change
  request).
- From the host: `check` (after each check of the watcher: the read, and what is gone dropped), `routes` (the status
  menu), `github.gh` (one GraphQL read per PR that moved), `report` / `recovered` (the Errors panel).
- From the check's files: `<state_dir>/dashboard-cards.json` (`bin/cardread.py`): each repo's `mine` with its
  `updatedAt`, so a quiet PR costs no read. `me` and `host` of each repo from the config.

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `check` and `routes` |
| `card(state_dir, repo, number, found=None, marked=None)` | the card's part: `{"threads", "changesRequested"}` or None (cards.py) |
| `take(state_dir, repo, number, ready)` | the comments to tell your session now, marked told: each one once; none while `ready()` says nobody can take them (told.py) |
| `MARK`, `MARKS` | the status menu's address, `POST /api/teamcomments/mark` `{"repo", "pr", "id", "mark"}`, and its words |
| `found`, `marked` | the read and your marks, read once for every card |
| `FOLDER` | its folder in the state folder |

## The files it owns

- `<state_dir>/team-comments/read.json`: the check's read, written whole: `{"<repo>#<n>": {updatedAt, readAt,
  changesRequested, threads: [{id, path, line, outdated, url, by, answered, comments: [{id, by, at, text, url,
  mine}]}]}}`. Only threads open on GitHub whose first comment is not yours; a PR of yours no longer open goes.
- `<state_dir>/team-comments/marks.json` (and its `.lock`): `{"<repo>#<n>": {thread id: mark}}`, written by the
  dashboard; a thread or PR no longer read loses its marks at the next check.
- `<state_dir>/team-comments/told.json` (and its `.lock`): `{"<repo>#<n>": {"ids": [comment ids told]}}`.

## How it reads GitHub

After each check, for each PR of yours whose `updatedAt` moved since its last read (or never read), and every 10 min
for one with an open thread or a change request (GitHub's `updatedAt` does not count a resolve): one GraphQL read of
its last 100 reviews and its review threads (100 per page, 10 pages at most), each thread's first 50 comments. A
reviewer asks for changes while their last approval, change request or dismissal is a change request; a pr-review
lock or the old guard's hold says nothing. A repo the check did not read well keeps its PRs as last read; a read that
fails keeps the PR's last read and is tried again at the next check, one record in the Errors panel unless the
check's own chip says it.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, `register` |
| `read.py` | the read and its file |
| `marks.py` | the status menu's marks |
| `told.py` | what your session was told |
| `cards.py` | what the card shows |
| `routes.py` | the status menu's address |
