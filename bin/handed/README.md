# handed

A change the ticket's session hands the PR's fix session through PR Watch. The fix session stages it, says it is done
and `fixes-staged`, and PR Watch pushes it with the findings' fixes. A word relayed by another session never moves
anything: only the fix session's own command counts.

- `pr-watch-ctl.sh change <repo> <pr> "<what>" [--why <link>] [--finding <id>]` (`bin/handchange.py`): kept as open, with the
  session that ran it (`TERMINAL` from a terminal), and told to the PR's fix session as a message of its threads
  (kind `change`, sent with Auto-fix on or off: `thread.ASKED`). Its id is `h1`, `h2`, … per PR. `--finding f1` (an open finding, else refused) says it is that
  finding's fix; a "what" naming the AC of an open finding ("the AC 9 fix") rides with it too (`handchange.rides()`).
  The card then shows it only in that finding's details (`mineItems.riders()`), as long as the change is open and
  the finding too; settled, it has its own row again.
- The card lists it among the open items (`dashboard/ui/mineitems/`, kind `change`), under the session told
  (`dashboard/ui/mineowners/`), else under No session; settled as "done", then "pushed"; a move hand ("onto <sha>") a newer move replaces is closed "replaced by h3", one naming the PR's head "done in <sha>", both folded under settled and no longer waited for.
- `pr-watch-ctl.sh change-done <repo> <pr> <h-id> "<what it did>" [--folder <path> | --diff <file>|-]`: the fix
  session staged it there, checked as a teammate's comment's fix is (`bin/fixplace.py`); it goes to the review as
  "fixed locally" with that place, once per head the review is at (`handchange.ask_review()`, again at each carry
  turn: one done while the review was behind goes once it reaches that head).
- Auto-push (`bin/pushready.py`): a change not done holds the push; one done after the review's last read waits for
  that read, unless it has no new code (the work is the patch the review last read): that counts as read
  (`done.read`); the rest go with the findings' fixes, named "handed by <session>: <what>". The push seen
  (`bin/pushseen.py`) marks each one pushed. The review never answers a handed change (`threadreply.py` refuses its
  id): only its fix session does, with change-done.

## What it gives

| Name | What it does |
|---|---|
| `of(state_dir, repo, number)` | the PR's changes, `{id: change}` |
| `add`, `done`, `mark` | one handed (its id); the fix session's word; fields of its `done` set |
| `flow(state_dir, repo, number, head, since)` | `{"open", "fixed", "unread"}`: what Auto-push waits for |
| `unasked(state_dir, repo, number, head)` | the ones done the review was not asked to read at its head |
| `fixes`, `pushed` | each one done in a few words for the push's message; the ones the push carried |
| `card(state_dir, repo, number, head)` | the card's list; `closed` says why a hand needs no answer |
| `replace_moves(state_dir, repo, number, new_id)` | a new move hand closes the older open ones |
| `rebased(state_dir, repo, number, head, now)` | a rebase done and not pushed: `{"id", "sha", "at", "by", "ends"}`, else None |
| `local_sha(what, folder, head)` | the sha of the rebase a done change made in its folder, "" for none |

## The file it owns

- `<state_dir>/handed/changes.json` (and its `.lock`): `{"<repo>#<n>": {"h1": {what, why, by, at, finding (when given), done: {did, at,
  head, folder | diff, rebased, asked, pushed, pushed_at}}}}`. A diff goes once the review is asked to read it.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `store.py` | the file |
| `settled.py` | where each change stands, and the card's list |
| `rebased.py` | a rebase done while the PR's head is still the old one: its sha, and when its push is expected |
