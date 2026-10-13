# A session's ack names the comment it was told, not old findings

Found 2026-10-09 on billing #194 (the maintainer: "yes, queue the ack fix").

## What happened
- 11:08 the private review told API-4424-billing findings f1, f2; both were settled and fixed by 11:13.
- 12:40 PR Watch told the same session Lena's new comment c14701 (team-comments/told.json: ids [14701];
  tell.json `told.ids` null).
- The session ran `pr-watch-ctl.sh ack billing 194` with no id. The timeline and actions.log say
  "API-4424-billing said ack on f1, f2", and talk.json moves f1, f2's answer to 12:40.
- The card reads as if the session took the old findings again, and says nothing about c14701 being taken.
  The maintainer read it as stuck.

## Why
`bin/answers.py` `known()` = the ids in the thread's `told` (findings and checks) + the open findings. A team comment
told to the session is not in it, so "all" means f1, f2 (still in `told` though fixed), and `ack … c14701` is refused
as unknown.

## Expected
1. A comment told to the session is an id it may answer: `c14701` (as the tell line names it).
2. No id or "all" means what is still open for the session: the last tell's items, not findings already fixed or
   settled. Here: c14701.
3. The line reads "API-4424-billing said ack on c14701"; the card says the session is on c14701.
4. Settled findings keep their answer and time; an ack never rewrites them.

## Tests
- ack with no id after a comment tell → c14701 only; f1, f2 unchanged in talk.json.
- `ack billing 194 c14701` → accepted.
- ack with no id and nothing open → exit 1, "nothing open to answer", known ids listed.
