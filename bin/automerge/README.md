# automerge

Merge, the last switch of My PRs' flow (`auto_merge.on`, off by default): at each check, inside the working hours, a
PR of yours whose base is its repo's main branch, approved (GitHub's review decision, and a person's approval of its
current commit: below), every check green, mergeable,
not a draft, with nothing open on its card (no open finding, fix only in your checkout, teammate's comment or call,
no private review running or queued), is merged with `gh pr merge --<method> --match-head-commit <the head it read>`.
The method is Settings → My PRs (`auto_merge.method`: squash by default, merge or rebase). Never `--admin`, never
GitHub's own auto-merge: the repo's branch rules still decide. A PR into another branch is never merged.

Only a head that is current with main merges. Where the repo has a Stale main check, that check says it. Where it has
none, the check's compare with main does: a PR behind main waits ("waits: behind main"), and one not compared yet
waits too ("waits for a compare with main"). After the branch is updated, its new head waits for its own green
checks. A PR that removes a method can break main with no conflict, when a PR merged before it still calls that
method. So one PR merges per repo at a check: main moved, and the others wait for the next check, which compares them
with it.

Only a person's approval of the PR's current commit counts. GitHub's review decision can stay "approved" after a push
in a repo that keeps approvals, and an approval PR Watch gave by itself on a teammate's side (core/reviewbody.py
`is_own()`) is no person's look. So an approval counts when a person gave it at the head, or at an earlier head whose
patches the head keeps: every push since only rebased it (git range-diff "=", as Auto-rebase compares). The card
then says "waits for an approval of the new commit" (with no person's approval at all, "waits for an approval"). The
watcher's check compares each earlier approved head with the head once, in pr-watch's clone, only while GitHub says
approved; a compare that fails is tried again at the next check, and the PR waits meanwhile.

A merge GitHub refuses is kept with its answer, shown on the card in amber, and tried again at the next check, once;
a new head starts again. A failure that is not GitHub's answer (the network, GitHub down, the rate limit, the login)
counts no try: it goes up as the step's error and the next check tries again. A merge is one line in actions.log
(Activity: "merged #73 · squash") and one notification. While Merge is on, each card of yours has one line: a green
"merges when approved and green", or the first thing it waits for ("waits for an approval", "waits for checks"),
"not merged: its base is feature/x", the refusal, or "merged · squash" until the next check reads it. While the PR's
story waits for someone outside GitHub (a wait mark, `bin/waitmark.py`: the facts' `waitsFor`), it is never merged and
the line says so first, in amber: "held: waits for Lena". When GitHub blocks the merge (its `mergeStateStatus` is
`BLOCKED`) while nothing on the card holds it, the PR is not tried and the line says why, in amber: "GitHub blocks
the merge: test, Code Quality never ran on this PR" when an open PR into the same base ran checks this one never ran
(a PR opened into a feature branch and moved to main later), else "GitHub blocks the merge: a rule of the repo PR
Watch cannot read".

## What it takes

- From core: `core.files` (its file, written whole under its lock), `core.clock` (stamps, and times in words), `core.github`
  (`failure_kind`: a refusal or not).
- From the host: `settings` (its block of config.json, with its defaults), `github.gh_text` (the merge), `clock`,
  `notify` (by the rule every part keeps), `log` (actions.log).
- From the top, as arguments: each PR's facts, and for the compare of an earlier approved head, `same(old)` (the top
  calls bin/rebase/'s `same_patches()`). The watcher's step (`bin/minesteps.py`, after Auto-rebase) reads them
  from the cards the check wrote and the state folder (`bin/mergefacts.py`); the dashboard (`dashboard/mine.py`)
  from what it has read for the card already.

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `settings`: `auto_merge` = `{"on": false, "method": "squash"}` |
| `on(config)`, `method(config)` | the switch; how it merges (an unknown method: squash) |
| `run(host, config, repo, prs, main)` | one repo's turn at a check: merges the ready ones, forgets the PRs no longer open; the actions.log lines |
| `line(config, records, repo name, pr, main)` | a card's line while it is on: `{"kind": ready \| waits \| checks \| held \| blocked \| base \| refused \| merged, "text"}` (held: its story waits for someone, `bin/waitmark.py`) (blocked: GitHub holds it, nothing on its card does) (checks: it waits only for the required checks that run, `rules.only_checks()`); None while off |
| `records(state_dir)` | what it did, for `line()` |
| `waits(pr, main)` | `(kind, words)`: what a PR waits for, in order (`rules.py`'s table) |
| `approvals(reviews)` | the commits a person approved, from gh's `latestReviews` (PR Watch's own left out): the facts' `approvedAt` (`bin/cardread.py`) |
| `compare_approvals(state_dir, key, pr, same, commits=None)` | the watcher's check: the earlier approved heads (or `commits`: Ask again's reviewers', `bin/reviewask/`) the head only rebased, compared once per head and kept: the facts' `sameAs` (`bin/mergefacts.py`) |
| `stands(pr, commit)`, `not_compared(state_dir, key, head, commits)` | a review given at `commit` still holds for the head (Merge's `covered()`, and Ask again's lost); the commits the compare could not tell yet |
| `compared(state_dir)`, `same_as(table, key, head)` | what the compares kept, and a card's `sameAs` from it (`dashboard/mine.py`) |
| `REVIEW` | the rows of that table for what its private review leaves open, `[(holds(pr), words(pr))]`: My tickets' Ready waits for them too (`bin/tickets/ticketflow.py`) |
| `RULE`, `METHODS`, `DEFAULTS` | Settings' list (`bin/setup.py` RULES), its choices, its defaults |

## The files it owns

- `<state_dir>/automerge/tries.json` (and its `.lock`): `{"<repo>#<n>": {head, tries, refused, merged, method, at}}`,
  per PR at the head it tried; a PR no longer open goes at the next check that read its repo.
- `<state_dir>/automerge/rebased.json` (and its `.lock`): `{"<repo>#<n>": {head, same, changed}}`, per PR at the
  head compared: the earlier approved heads it only rebased, and those with other patches; a PR no longer open goes
  the same way.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, `register` |
| `rules.py` | what a PR waits for, in its card's words |
| `approval.py` | whether a person's approval covers the head, and its file |
| `merge.py` | the merge at a check, and the card's line |
| `record.py` | its file |
