# fixpush

Auto-push: once every finding of your PR's private review is settled (fixed and checked by the review on the staged
change, or agreed not a problem, none gone to you) and every teammate's open comment too (your session said it fixed,
read by the review since, or not changed: `bin/pushready.py`), pr-watch tells your Claude session to push the fixes,
folded into the PR's one commit and force-pushed with a lease on the old head, not added as a second commit; any PR
comment follows its own rules. The word to push says the switch is your yes. So your session pushes without asking
you, unless what is staged is not what the review read, or a test fails. pr-watch never commits or pushes. A push
whose change over the head reviewed is the change the review read counts as reviewed, a new commit on top or the PR's
commit amended and force-pushed alike; the card then says "pushed 4a1b2c3 · fixed “Rename the amount field” and 1 handed change ›" (in words: dashboard/ui/itemwords/), and your session is told to
post its replies to the comments that push fixed, then to resolve the threads that are fixed and keep open, with a
reply saying why, the ones it disagrees with or that wait on something. pr-watch never resolves a thread. A switch
beside the PR's Auto-fix, on by default; off, the fixes stay staged for your push and Post stays yours. Enable
Auto-push, beside Enable Auto-fix on the My PRs title (`auto_push.on`, on by default), off hides every card's switch
and keeps the fixes staged, each PR's own kept for when it is on again.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.clock` (stamps). From the thread feature's
  api: `key_of` (one key per PR, as talk.json's).
- Nothing from the host: it hooks nothing. The top calls its api: the offer and its checks (`bin/pushfixes.py`:
  the checkout's look, the words to your session; `bin/pushready.py`: what it waits for), the push seen
  (`bin/pushseen.py`, from `bin/localreview.py`'s landed()), the replies (`bin/postreplies.py`), the threads' turn
  (`bin/threadcarry.py`), the hook at a session's prompt (`bin/threadhint.py`), the calls (`bin/needsyou.py`), the
  card and the title's Enable Auto-push (`dashboard/mine.py`) and its switch (`dashboard/minethread.py`).

## What it gives

| Name | What it does |
|---|---|
| `read`, `of`, `change`, `drop` | the file, one PR's entry, an entry changed, a merged PR's gone |
| `enabled`, `ENABLE_OFF` | Push in My PRs' flow, Enable Auto-push (on unless turned off), and why a PR's switch does not turn while it is off |
| `on`, `put` | the PR's Auto-push (on unless turned off), and its switch set with a settings.log line |
| `offered` | your session is told the push of one work read once (two turns at once tell it once) |
| `nothing_to_push` | what a fix that changes no file of the repo is told: nothing to push, apply it yourself (`nopush.py`) |
| `offer`, `replies`, `READY` | the words to your session (push, the switch as your yes; post the replies), the card's line while it pushes |
| `ONE_COMMIT`, `THREADS` | how a fix is pushed (into the PR's one commit), and what your session does with the threads after the push: every message about a push or a teammate's comment says them (`bin/myprs/findingwords.py`, `bin/devtell.py`) |
| `pushed`, `held`, `shown` | the card's line: the push seen at the PR's head, or why your session was not told |

## The file it owns

`<state_dir>/fixpush.json` (and its `.lock`): `{"<repo>#<PR>": {"stay", "offered", "pushed": {"sha", "ids", "from",
"at"}, "held": {"why", "needs", "patch", "head", "at"}}}`. "offered" is forgotten when the switch flips; "pushed" is
written only for a push your session was told to make. A PR's entry goes when it is merged or closed.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, the switch, the card's line |
| `record.py` | fixpush.json: the switch, the offer, the push seen and why your session was not told |
| `words.py` | what it says: the offer, the replies, the card's lines |
| `netfail.py` | a step of your session that failed on the network (`net-failed`): the pause begins, and once the health check is green the session is told once to finish it (push, replies, description), its wait mark on you cleared |
| `nopush.py` | a fix sent as a diff of files outside the repo (a description, a reply): done at once, the session told there is nothing to push |
