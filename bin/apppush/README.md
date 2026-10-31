# apppush

PR Watch pushes the fixes a session staged. The fix session stages its work (`git add`), answers each finding, comment
and handed change, and runs `pr-watch-ctl.sh fixes-staged <repo> <pr> [--note <file>] [--folder <path> | --diff <file>|-]`.
Once the review read what was staged and every finding and comment is settled (`bin/pushready.py`), PR Watch folds the
change into the PR's one commit in its own clone (never your checkout), pushes with a lease on the head the review read,
posts the session's note as one PR comment and the replies the session drafted. No session is told to push, and none
commits or pushes (the maintainer, 2026-10-27: "Yes, PR Watch pushes").

## What it takes

- From core: `core.git` (git in PR Watch's clone), `core.log`, `core.files`, `core.clock`. From the rebase feature's api: `clone_holding` (the clone with the head
  reviewed), `steps.push` (the push with a lease), `steps.committer`, `localbranch.follow` (your own branch moved when it
  sits clean). From `branchhold`: the push job takes the branch and gives it back. From `fixpush`: the file it writes.
  From the reviews' api: the private review's record (`private_record`, `private_record_path`) and `localgit` (the git
  reads of the work, its patch id). From the host: `report`.
- From the top, as a `Top` (`top.py`; the app's is `PUSH_TOP` in `bin/pushfixes.py`): the work the review read
  (`current`, `in_place`, `SENT`), `landed` (moves the review to the pushed head; `bin/pushseen.py` posts the replies
  there), `announce` (a call on the card), `who`, `refusal` (`bin/takeover.py`), `empty`, `card_pr` and `fix_place`
  (`bin/commentreport.py`), and `off` (the switch that keeps PR Watch from pushing).

## What it gives

| Name | What it does |
|---|---|
| `run(host, top, config, repo, number, record, now)` | pushes the staged fixes when the branch is free; True when pushed |
| `after_rebase(host, top, config, repo, number, result, now)` | a rebase ended: its wait cleared; staged fixes that are another change on the new head are read again |
| `stage(top, config, repo, number, note, …)` | keeps the staged work, tells the review to read it, gives the branch back |
| `USAGE` | the usage text of `fixes-staged` |
| `Top` | the type of what the top hands over |

`bin/pushfixes.py` calls `run()` from the threads' turn (`push_settled()`), after its checks of your checkout, and its
`main()` is the command line of `fixes-staged`.

## The file it writes

`fixpush.json`'s `staged` field of a PR (`{"folder", "diff", "note", "at"}`), cleared by the push or by a
refusal. A push refused for a newer head on GitHub (the lease) goes back to In review: the card says "not pushed: pushed
meanwhile: the review reads the new head".

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `top.py` | `Top`: what the push takes from the top |
| `staged.py` | `stage()`: the session's word that every fix is staged (`fixes-staged`'s work) |
| `rebased.py` | after a rebase: the review's read of the staged work kept or taken back |
| `push.py` | the push: a worktree at the head reviewed, the change applied and folded, pushed with a lease, the note posted |
