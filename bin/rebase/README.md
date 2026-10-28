# rebase

Auto-rebase and the conflict check: your PRs behind main rebased and pushed (the switch next to My PRs' title, and
Rebase now), the PRs of yours built on one it pushed moved with it, a push of yours told apart when it only rebased a
PR, and each open PR trial-merged into main so that only one in conflict gets a short pass. One job per module:

- `auto.py`: Auto-rebase's switch and one repo's turn at the watcher's check; one run at a time on this Mac.
- `steps.py`: one PR's rebase, step by step, in a worktree of pr-watch's clone: your checkout, someone else's
  commits, the rebase, the repo's check, the push with lease, the comment, the private review (the top's).
- `conflictrebase.py`: the rebase of a PR in conflict with main for its conflict session (`bin/conflictsession/`), with
  `git rerere` on: a resolution seen before is replayed and pushed; else it stays stopped at the files, and once the
  session staged them it continues and pushes with a lease (`steps.finish()`).
- `held.py`: a PR whose fix session holds the move unpushed in its worktree is left alone until its push.
- `outcome.py`: what became of a PR at a turn: tried already, on main already, its result kept and said.
- `results.py`: what Auto-rebase last did to each PR, and pr-watch's own pushes of it.
- `stack.py`: the PRs of yours built on one it pushed, moved after it with `git rebase --onto`.
- `stackstates.py`: the table "stack" of a PR built on another (below merged, rebased, retargeted, skipped, handed,
  kept): one line of the state log per move.
- `basemerged.py`: a PR whose base PR merged gets main as its base first, then moves onto main.
- `now.py`: Rebase now and Rebase all behind: the question first, then the run in a process of its own.
- `words.py`: the PR comment after a push, and the card's line.
- `localbranch.py`: your own checkout: what in it forbids a push, and your branch moved when it is safe.
- `rangediff.py`: what git range-diff says about a rebase. `linemap.py`: where a line moved between two heads.
- `samepatches.py`: whether a push to a PR of yours only rebased it (no patch changed).
- `clone.py`: pr-watch's own clone of a repo, made the first time (git's own tidy-up off) and fetched; the repo's
  default branch; the clone holding given commits, fetched by their sha.
- `conflicts.py`: the conflict check (`git merge-tree`, no Claude), decided as an event by its pass.
- `conflictpass.py`: the conflict pass, a kind of short pass (`bin/shortpasses/`): its decision as an event, its
  prompt, its allowed list, its check before a start and its two commands.
- `conflictrecord.py`: the conflict check's record, your card's part of it, and its one comment on a PR.
- `conflictsteps.py`, `conflicthunks.py`: the conflict pass's two steps, conflict-start and conflict-end.

DECISIONS.md: "Auto-rebase is off by default, one switch next to the My PRs title, and never overwrites or guesses",
"A rebase by pr-watch moves the PRs of yours built on the rebased one", "When the PR yours is built on merges,
Auto-rebase sets your PR's base to main first, then moves it onto main", "A rebase's PR comment (Auto-rebase or Rebase
now) says only what the PR's readers need", "Auto-rebase is one switch for every repo, none per repo", "Rebase now and
Rebase all behind ask first; the automatic rebase never asks", "After a rebase's push, your local branch follows only
when it is safe", "A rebase that changes no patch keeps its review", "A conflict with main gets a short pass that
suggests the resolution; finding it is code".

## What it takes

- From the host (`core/host.py`): `github` (`gh`, `gh_text`: the PR's commits and its comment, Rebase now's facts,
  the default branch, the clone the first time), `clock()` (each result's time), `log(state_dir, line)` (one line in
  `actions.log` per push, skip and Rebase now), `report(…)` (a skip's warning and Rebase now's error, to the errors
  point) and `fire("rebase.done", config, repo, number, result)` (its own point; after each push, skip or base set alone:
  `bin/rebasetell.py` hooks it and tells the PR's ticket's session in one line).
- From core: `core.git` (git in pr-watch's clone, with gh as the login of an https origin; the fetch from origin),
  `core.files` (a state file written whole), `core.github` (`login_problem`: never a push where gh is someone else;
  `pr_url`), `core.clock`, `core.log`.
- From the settings feature's api: `pr_settings` (the conflict pass's switch, and a PR that is Not reviewed).
- From the short passes' api: `wanted` and `decide` (the conflict pass decided as an event) and `Top`'s type.
- From the top, as arguments:
  - `review(config, repo, number, result, moved)`: what becomes of a PR's private review after the push
    (`bin/myprs/selfcarry.py`'s `review_after_rebase()`): `"carried"`, `"rebased"` or None. `moved(path, line)` is where
    main's changes put a line of the old head.
  - `sessions()`: the review sessions that run now (`bin/background.py`'s `listing()["sessions"]`), for Rebase now;
    the watcher passes `busy` (`busy()` of them) to `run_repo`.
  - `top`: the short passes' `Top` (`bin/shorttop.py`), given with the host to `conflict_pass` by
    `bin/shortpass.py`: automatic review's decision and its daily count, the queue.
  - `stop()`: the watcher shut down meanwhile.
- From the environment: `PR_WATCH_REBASE_CHECK_SECONDS` (the repo's check at most, 1800 s),
  `PR_WATCH_LOCAL_REMOTES_ONLY` (the test sandbox: no push to a real remote).

## What it gives

It hooks no point; it offers `rebase.done` (`POINTS`), fired after each push, skip and base set alone. The top calls
its api and hears its results on that point. Each name is
typed. The functions that need the host take it first.

| Name | What it gives | Who calls it |
|---|---|---|
| `on(config)` | Auto-rebase on (`auto_rebase.on`), off unless turned on | `bin/minesteps.py`, `dashboard/server.py` |
| `run_repo(host, config, repo, mine, review, busy, stop, forget)` | one repo's rebases at the watcher's check: the PRs built on one it pushed and one whose base PR merged too; its `actions.log` lines | `bin/minesteps.py` |
| `busy(sessions, repo_name)` | the PR numbers of a repo a review pass runs on now | `bin/minesteps.py` |
| `turn(config, wait)` | the turn of the rebases on this Mac, held while the block runs; None when one runs and `wait` is False | `bin/clonetidy.py` |
| `press(host, config, request, sessions)` | Rebase now's answer: with `"ask"` what each PR would do or why not, else its run started | `dashboard/server.py` |
| `run_now(host, config, keys, sessions, review)` | the run of a press, one PR after another, and the PRs built on each | `bin/rebasenow.py` |
| `now_state(config)` | Rebase now's run for the page: `{"running", "summary"}` | `dashboard/server.py` |
| `results(config, repo_name)` | what it last did to each PR: `{number: result}` | `dashboard/mine.py`, `bin/mergefacts.py` |
| `result_card(result, head)` | what a card shows of a result at its head, or None | `dashboard/mine.py` |
| `session_line(result, again)` | a result in one line for the PR's ticket's session (again: Auto-rebase is on), or None | `bin/rebasetell.py` |
| `fix_pushed(host, config, repo_name, number, old, new)` | keeps a push PR Watch's own fix session made on Auto-push's word, so the PRs built on it follow | `bin/pushseen.py` |
| `STACKED` | the parent kinds of a result of a PR built on another of yours | `bin/stackhand.py` |
| `STACK_STATES`, `stack_moved(state_dir, repo_name, number, to, by, why)` | the state table of a stacked PR, and a move of one in it (one line of state-machine.log) | `bin/statesctl.py`, `bin/stackhand.py` |
| `waits_on(mine, pr, results)` | pr-watch's push of the PR this one is built on, while it may have left it behind | `dashboard/mine.py` |
| `default_branch(host, repo)` | the repo's default branch, as GitHub names it | `bin/watch-prs.py` |
| `clone_holding(host, config, repo, *shas)` | pr-watch's clone when it has these commits, fetched now, else "" | `bin/localreview.py` (`landed()`) |
| `local_problem(repo, where, branch, head)` | (why, words) when your own checkout (the repo's Local folder) forbids a push of the branch, else None | `bin/devsession/fixhold.py` |
| `local_folder(repo)`, `local_tip(folder, branch)` | your own checkout's folder, and your branch's tip there, or None | `bin/devsession/fixhold.py` |
| `range_diff(git, where, …)`, `holds_merges(git, where, base, head)` | git range-diff's verdict on a PR's patches and the files whose patches changed; a merge commit in a range | `bin/watch-prs.py` (the pass after an update) |
| `RANGE_PAIRED` | git range-diff's flag that pairs each commit with its old self, however much its patch changed | `bin/selfrecheck.py` (a recheck's range line) |
| `line_map(where, old, new, path, line)` | where a line of a file at `old` is at `new` | `bin/localreview.py`, `bin/myprs/selfcarry.py` |
| `same_patches(host, config, repo, number, old, read_base, head)` | (the clone, the base, the commit it sits on) when a push changed no patch, else None | `bin/myprs/selfcarry.py` (`carried()`) |
| `committer(where, repo)` | the git environment that names the committer of rebased commits: empty when your own checkout has an identity, else your login | `bin/fixmove.py` |
| `conflict_card(config, repo_name, number, head)` | your card's conflict while it conflicts at this head, with its suggestions | `dashboard/mine.py` |
| `conflict_start(host, config, repo, pr, base, review)`, `conflict_solved(…)` | the conflict session's rebase: (the files left to solve, None) while it is stopped, ([], the PR's result) once it went through and was pushed | `bin/conflictsession/` |
| `conflict_drop(config, repo_name, number)`, `conflict_folder(config, repo_name, number)` | gives that rebase up and removes its worktree; the worktree's folder | `bin/conflictsession/` |
| `conflict_pass(host, top)` | the conflict pass, a kind of short pass: its words, its look at the watcher's check, its two commands, its check before a start, its prompt and allowed list | `bin/shortpass.py` (it registers it) |

## The files it owns

- `<state_dir>/rebase/<repo>.json`: `{"<pr>": result}`, what it last did to each PR (`results.py`), with pr-watch's
  last five pushes of it (a push of PR Watch's own fix session among them, marked `"fix"`); the results of PRs no
  longer open go.
- `<state_dir>/rebase/now.json`: Rebase now's run, `{"pid", "running", "summary"}`; `<state_dir>/rebase/.turn`: one
  rebase run at a time (a lock); `<state_dir>/rebase-now.log`: the run's own output.
- `<state_dir>/conflicts/<repo>.json`: the conflict check's record (`conflictrecord.py`).
- `<state_dir>/checkouts/.rebase/<repo>-<PR>`: one rebase's worktree, removed after.

It shares `<state_dir>/checkouts/<repo>`, pr-watch's own clone, with the review passes (`bin/background.py` trusts it
for Claude Code when a pass starts there), and writes its lines in `actions.log` and its warnings in `errors.log`
through the host. In your own checkout (`repos[].folder`) it only moves your branch to the rebased head when it sits
clean at the old one.

## Its tests

`tests/` in this folder, on the test kit, as plain functions or with git in folders of their own: seconds, no install,
no gh, no Chrome. `test_api.py` checks the contract: the names above, each typed, and pyright finds no fault in the
modules (`tests/typecheck.py`, on this Mac only). `test_auto.py` (a rebase pushed to a local bare remote, its skip,
the review the top gives, Rebase now's question), `test_conflicts.py` (the check and the pass's end),
`test_conflictrebase.py` (a conflict stopped, solved and pushed with a lease, replayed by rerere), `test_conflictpass.py` (the pass built with a Top of the test's own: its decision, its commands, its check before a
start, its prompt), `test_results.py`, `test_stack.py`, `test_linemap.py`, `test_words.py`. The top's parts keep
their tests with an install, the fake gh and the fake claude: `tests/test_rebase.py`, `tests/test_rebasestack.py`,
`tests/test_conflicts.py` (the whole conflict pass).

## Still at the top, and why

- `bin/rebasenow.py`: Rebase now's run keeps its path and command line (a press starts it; the tests run it). It
  reads the config and passes the review sessions and the private review's carry-over in.
- `bin/myprs/selfcarry.py`: what becomes of your PR's private review after a rebase (`review_after_rebase()`,
  `carried()`): the private review's record is My PRs' (it moves with that feature's later parts).
