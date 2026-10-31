# fixpush

Auto-push: once every finding of your PR's private review is settled (fixed and checked by the review on the staged
change, or agreed not a problem, none gone to you) and every teammate's open comment too (your session said it fixed,
read by the review since, or not changed: `bin/pushready.py`), and your Claude session said its fixes are
staged (`fixes-staged`, `bin/apppush/`), and the review read them, PR Watch pushes them, folded into the PR's one
commit and force-pushed with a lease on the old head, not added as a second commit. It posts the session's push note
and its replies. No session is told to push. A push
whose change over the head reviewed is the change the review read counts as reviewed, a new commit on top or the PR's
commit amended and force-pushed alike; the card's Push step then says "pushed 4a1b2c3 · fixed 3 ⌄", the ⌄ lists each fix (in words: dashboard/ui/itemwords/), and your session is told, as a fact, to
resolve the threads that are fixed and keep open, with a reply saying why, the ones it disagrees with or that wait on
something. pr-watch never resolves a thread. A switch
beside the PR's Auto-fix, on by default; off, the fixes stay staged for your push and Post stays yours. Enable
Auto-push, beside Auto-fix on the My PRs title (`auto_push.on`, on by default), off hides every card's switch
and keeps the fixes staged, each PR's own kept for when it is on again.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.clock` (stamps). From the thread feature's
  api: `key_of` (one key per PR, as talk.json's).
- From the top, as a `Top` (`top.py`; the app's is `FIX_TOP` in `bin/pushfixes.py`): `SENT`, `LOCALLY`, `ctl`,
  `network_failure`, `clear_wait`, `settled`, `unanswered`, `mark_done`, `record_path` and `read`, for `netfail.py` and
  `nopush.py`.
- Nothing from the host: it hooks nothing. The top calls its api: the push and its checks (`bin/pushfixes.py`:
  the checkout's look; `bin/apppush/`: the push itself; `bin/pushready.py`: what it waits for), the push seen
  (`bin/pushseen.py`, from `bin/localreview.py`'s landed()), the replies (`bin/postreplies.py`), the threads' turn
  (`bin/threadcarry.py`), the calls (`bin/needsyou.py`), the
  card and the title's Auto-push (`dashboard/mine.py`) and its switch (`dashboard/minethread.py`).

## What it gives

| Name | What it does |
|---|---|
| `read`, `of`, `change`, `drop` | the file, one PR's entry, an entry changed, a merged PR's gone |
| `enabled`, `ENABLE_OFF` | Push in My PRs' flow, Auto-push (on unless turned off), and why a PR's switch does not turn while it is off |
| `on`, `put` | the PR's Auto-push (on unless turned off), and its switch set with a settings.log line |
| `claim_staged` | the staged fixes claimed for one push (two turns at once push once) |
| `nothing_to_push` | what a fix that changes no file of the repo is told: nothing to push, apply it yourself (`nopush.py`) |
| `replies`, `READY` | the words to your session (the replies are posted, settle the threads), the card's line while it pushes |
| `ONE_COMMIT`, `THREADS` | how a fix is pushed (into the PR's one commit), and what your session does with the threads after the push: every message about a push or a teammate's comment says them (`bin/myprs/findingwords.py`, `bin/devtell.py`) |
| `other_comments` | the comments of other PRs a change came under, as items (`others.py`), kept with the push for its list |
| `pushed`, `held`, `waits`, `foreign`, `shown` | the card's line: the push seen at the PR's head, why PR Watch did not push, the branch held by another job, or the ids of another PR a change came under |

## The file it owns

`<state_dir>/fixpush.json` (and its `.lock`): `{"<repo>#<PR>": {"stay", "offered", "staged": {"folder", "diff",
"note", "at"}, "waits", "foreign", "pushed": {"sha", "ids", "others", "from", "at"}, "held": {"why", "needs", "patch",
"head", "at"}}}`. "staged" is the session's `fixes-staged`, until PR Watch pushed or gave it up; "waits" is the job that
holds the branch; "others" (the items of `foreign`'s ids) moves into "pushed" with the push; "offered" is forgotten when the switch flips; "pushed" is written only for a push PR Watch made. A PR's entry goes when it is merged or closed.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, the switch, the card's line |
| `record.py` | fixpush.json: the switch, the offer, the push seen and why your session was not told |
| `words.py` | what it says: the offer, the replies, the card's lines |
| `netfail.py` | a step of your session that failed on the network (`net-failed`, whose command line runs in `bin/pushfixes.py`): the pause begins, and once the health check is green the session is told once to finish it (replies, description), its wait mark on you cleared |
| `nopush.py` | a fix sent as a diff of files outside the repo (a description, a reply): done at once, the session told there is nothing to push |
| `top.py` | the shape of what `netfail.py` and `nopush.py` take of the top |
