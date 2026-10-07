# merged

A PR that merged stays on the page for `merged_keep` (Settings → General, "Merged PRs stay for"; default 1 day, 0:
none), in GitHub's merged violet: others' in the Merged list at the end of All, one line each, yours in My PRs' last
group "Merged". × takes one off the page (nothing on GitHub); Delete remote branch deletes its head branch on GitHub,
after the page asks. The list's Clear all takes all of it off the page; its Delete merged branches… deletes their
branches, after one dialog that lists each it deletes and each it keeps. A merged
PR never starts a pass and never notifies: it is not one of the cards the watcher reads, only this feature's.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.clock` (stamps), `core.github`
  (`failure_kind`), `core.log` (`one_line`).
- From the host: `check` (after each check of the watcher: the read, and the old marks dropped), `routes` (×,
  Delete remote branch, Clear all, Delete merged branches…), `github.gh` (the search, the reads of open PRs on a branch, the delete), `clock`,
  `config`, `report` / `recovered` (the Errors panel), `log` (actions.log).
- `merged_keep` is a key of config.json of its own (`prwatch.DEFAULTS`, `setup.RULES`), not a block.

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `check` and `routes` |
| `cards(host, config, open repos)` | `{"prs": others', "mine": yours, "keep"}`: what the page shows, newest merged first, each with `byYou`, `branchState` (`there`, `deleted`, `fork`, `used`), `usedBy` and `refused` (cards.py) |
| `REMOVE`, `BRANCH` | `POST /api/merged/remove` and `POST /api/merged/branch` `{"repo", "pr"}`: one PR |
| `CLEAR`, `BRANCHES` | `POST /api/merged/clear` and `POST /api/merged/branches` `{"prs": [{"repo", "pr"}, …]}`: Clear all and Delete merged branches…, each PR as the one-PR address does it; `{"ok", "message", "results"}` |
| `LOCAL` | `BRANCH` and `BRANCHES`: the dashboard keeps them off the phone (`LOCAL_ONLY`) |
| `FOLDER` | its folder in the state folder |

## The files it owns

- `<state_dir>/merged/read.json`: the check's read, written whole: `{"<repo>#<n>": {repo, number, title, url,
  author, authorName, mine, mergedAt, mergedBy, branch, fork, branchThere, newCommits [{sha, title}],
  moreCommits}}`. Gone with `merged_keep` 0.
- `<state_dir>/merged/marks.json` (and its `.lock`): what you did, `{"<repo>#<n>": {mergedAt, removed, deleted,
  refused}}` (Clear all: a `removed` for each), kept 30 days past the merge at least, so a longer `merged_keep` later does not bring a removed card back.

## How it reads GitHub

One GraphQL search per host after each check (`is:pr is:merged merged:>=<now − merged_keep> repo:… repo:…`, 20 repos
per search at most, 5 pages of 100), with each branch's last commits to name those pushed after the merge. A repo
GitHub cannot search (renamed, gone, no access) makes it refuse the whole search: those repos are then searched one
by one. A repo not read keeps its last read; the failure is one record in the Errors panel unless the check's own chip
says it (not logged in, the rate limit, GitHub down, the host out of reach, the repo missing); the record closes once
every search answered. Delete remote branch reads the open PRs on the branch first (based on it, opened from it: two
reads), then makes one DELETE to `repos/<repo>/git/refs/heads/<branch>`, never tried again once it reached GitHub
(`core/github.py`). Delete merged branches… does the same for each branch the page sends, one after another.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, `register` |
| `read.py` | the search and its file |
| `marks.py` | × (`remove`), the branch deleted or refused, old marks dropped |
| `cards.py` | what the page shows |
| `branch.py` | Delete remote branch |
| `routes.py` | the four addresses |
