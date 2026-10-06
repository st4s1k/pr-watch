# talk

Each finding's talk between your Claude session and the review, kept by pr-watch: what your session says about a
finding (`pr-watch-ctl.sh reply <repo> <pr> <id> "<text>"`), what the review answers the same way, and what pr-watch
tells your session by itself (a review's result, a mark set on the card). The My PRs card shows the replies under each
finding. It replaced the channels (a shared chat file): nothing to join, nothing to watch.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.clock` (stamps).
- Nothing from the host: it hooks nothing. The top calls its api: the reply command (`bin/talkreply.py`), the carry
  (`bin/talkcarry.py`, `bin/talkreview.py`, `bin/devtell.py`), the card (`dashboard/talkcard.py`).

## What it gives

| Name | What it does |
|---|---|
| `say`, `threads`, `asks`, `waiting` | a message kept; each finding's replies; a message that waits for an answer; the findings whose last word is your session's question |
| `due`, `given`, `claim`, `release` | what goes to each side and how far it went; one run at a time |
| `told`, `unanswered` | the findings told to your session, and the ones it has not answered yet |
| `nobody`, `seen_in`, `drop` | why nobody took your session's messages; the folders your session sits in; a merged PR's talk gone |

## The file it owns

`<state_dir>/talk.json` (and its `.lock`): `{"<repo>#<PR>": {"log", "given", "giving", "told", "folders", "nobody"}}`,
written only when it changed (the dashboard redraws when it does). A PR's talk goes when it is merged or closed.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `record.py` | talk.json: what is said, what waits, what goes to each side |
| `tests/` | its tests on the test kit (`tests/kit.py`): seconds |
