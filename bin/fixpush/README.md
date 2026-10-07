# fixpush

Auto-push: once every finding of your PR's private review is settled (fixed and checked by the review on the
staged change, or agreed not a problem, none gone to you) and every teammate's open comment too (your session said
it fixed, read by the review since, or not changed: `bin/pushready.py`), your Claude session pushes exactly the
change the review read, with one command, in one commit, never a force push. A switch beside the PR's Auto-fix, on by default; off,
the fixes stay staged for your push. The card says "pushed 4a1b2c3 · fixes f1, f3", or why the push was held.
Enable Auto-push, beside Enable Auto-fix on the My PRs title (`auto_push.on`, on by default), off hides every card's
switch and keeps the fixes staged, each PR's own kept for when it is on again.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.clock` (stamps). From the thread feature's
  api: `key_of` (one key per PR, as talk.json's).
- Nothing from the host: it hooks nothing. The top calls its api: the command and its checks (`bin/pushfixes.py`:
  the git work, the offer to your session; `bin/pushready.py`: what it waits for), the threads' turn (`bin/threadcarry.py`), the hook at a session's prompt
  (`bin/threadhint.py`), the calls (`bin/needsyou.py`), the card and the title's Enable Auto-push
  (`dashboard/mine.py`) and its switch (`dashboard/minethread.py`).

## What it gives

| Name | What it does |
|---|---|
| `read`, `of`, `change`, `drop` | the file, one PR's entry, an entry changed, a merged PR's gone |
| `enabled`, `ENABLE_OFF` | Enable Auto-push next to the My PRs title (on unless turned off), and why the command refuses while it is off |
| `on`, `put` | the PR's Auto-push (on unless turned off), and its switch set with a settings.log line |
| `offered` | your session is told the push of one work read once (two turns at once tell it once) |
| `offer`, `message`, `READY` | the words to your session, the commit's message, the card's first line while it pushes |
| `pushed`, `held`, `shown` | the card's line: the push made at the PR's head, or why the push of the work read now was held |

## The file it owns

`<state_dir>/fixpush.json` (and its `.lock`): `{"<repo>#<PR>": {"stay", "offered", "pushed": {"sha", "ids", "from",
"at"}, "held": {"why", "needs", "tree", "patch", "head", "at"}}}`. "offered" is forgotten when the switch goes on again,
when the command is refused while Enable Auto-push is off, or when a hold in the checkout clears (your session is told
again). A PR's entry goes when it is merged or closed.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, the switch, the card's line |
| `record.py` | fixpush.json: the switch, the offer, the last push and why one was held |
| `words.py` | what it says: the offer, the commit's message, the card's lines |
