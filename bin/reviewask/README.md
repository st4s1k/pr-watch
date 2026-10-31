# reviewask

Asking reviewers on GitHub, so a PR of yours never waits for an approval nobody was asked for.

**Ask for reviewers** (Settings › Automation, `tickets.ask_reviewers`, on by default): at the check after PR Watch's
session's PR on a ticket is first seen (`bin/tickets/reviewers.py`), GitHub has requested its code owners. When it
requested nobody and no person reviewed the PR yet, one person who reviewed the repo's PRs merged in the last 30
days is requested. They take turns by login, so the next PR asks the next one. Never a bot (GitHub's Bot type, or a
login ending "[bot]"), never you, never a PR's author for replies on their own PR. Once per PR: the ticket's
`session.json` keeps `reviewersAsked`.

**Ask again after fixes** (Settings › Automation, `ask_again.on`, on by default): at each check, inside the working
hours, a person whose approval or change request on a PR of yours a push lost is requested again, once per push,
once their comments on it are answered (not one of theirs open on the card). Lost reads as Merge reads it
(automerge's `stands()`): their review is of an earlier head the head did not only rebase (git range-diff "="), or
GitHub dismissed it at an earlier head. A push that only rebased loses nothing, unless GitHub dismissed the
approval. A head the compare could not tell yet, a review with no commit in the read, or comments read before the PR's last update wait for the next check. Never a draft, never a bot, never you. Each ask is one line in actions.log: *"api PR 73: asked lena to review
again: a push since their review"*.

A request is `gh api -X POST repos/<owner>/<name>/pulls/<n>/requested_reviewers -f reviewers[]=<login>`. One GitHub
refuses (no collaborator, someone gone, an app it knows as a person) is passed: Ask for reviewers asks the next in turn, Ask
again keeps it asked for that push. No answer (the network, GitHub down, the rate limit, the login) raises: Ask for reviewers'
goes to the Errors panel (My tickets), Ask again's is the step's error; the next check tries again.

## What it takes

- From core: `core.files` (its files, written whole under their lock), `core.clock` (stamps).
- From the host: `github.gh` (the PR's requests and reviews, the merged PRs' reviewers, the request), `clock`, `log`
  (actions.log).
- From other features: automerge's `stands()` (whether a review still holds for the head), teamcomments' `bot()` and
  `same_login()`.
- From the top, as arguments: each PR's facts for Ask again (`bin/mergefacts.py` `asking()`, called by
  `bin/minesteps.py`): the card's `reviewedBy` (`bin/cardread.py`), `sameAs` and `unsure` (automerge's compare of
  each reviewer's commit with the head), `openFrom` (the logins with a comment still open).

## What it gives

| Name | What it does |
|---|---|
| `first(host, config, repo, number)` | after the PR is first seen: `[the login asked]`, or `[]` when GitHub requested someone, someone reviewed, or nobody is left to ask |
| `again(host, config, repo, prs)` | one repo's turn at a check: asks again whoever a push lost, forgets the PRs no longer open; the actions.log lines |
| `again_on(config)` | Ask again after fixes is on (unless config.json says false) |
| `reviewed(latest, me)` | from gh's `latestReviews`: each person's approval, change request or dismissed review, with its commit (the card's `reviewedBy`) |
| `to_compare(pr)` | the earlier heads its reviews that would still hold were given at: what the compare is asked |

## The files it owns

- `<state_dir>/reviewask/turns.json` (and its `.lock`): `{"<repo name>": {last, at}}`: whom Ask for reviewers asked last there.
- `<state_dir>/reviewask/again.json` (and its `.lock`): `{"<repo>#<n>": {head, asked, at}}`: whom a push's ask
  reached, at that head; a PR no longer open goes at the next check that read its repo.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `recent.py` | Ask for reviewers' ask: the recent reviewers, in turn |
| `again.py` | Ask again after fixes: who a push lost, once per push |
| `request.py` | one review requested on GitHub |
| `record.py` | its files |
