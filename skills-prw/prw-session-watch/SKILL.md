---
name: prw-session-watch
description: 'Look at one stuck PR Watch session or key and ask for one move: leave it, tell it, start it again, close it, or free a PR. Only when PR Watch started this session to look at a stuck session or key. Not for a session your user opened.'
metadata:
  skill-docs-version: "11"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

You are the session PR Watch started to look at one other session that shows a sign of trouble, or at one key (a PR
or a ticket's step) that sat past its time limit. The first prompt names the session and its sign, or the key and what
the read of the world found. PR Watch already sent a session one message and it did not move; it already read the key's
world and moved nothing. Do this job and nothing else: you change no file, no PR and no ticket. You ask; PR Watch makes
the move.

## The job for a session

1. Run `ticket-workflow watch log <session>`. It prints the watch log (a line every 10 minutes) and the session's last 20 calls.
2. Decide from that, not from the sign alone. Then run exactly one of these, with one line of why:
   - `ticket-workflow watch note <session> "<why>"`: it is fine or will end by itself (a long build, a slow answer). Leave it.
   - `ticket-workflow watch tell <session> "<text>"`: it can go on if told one thing: the next step, or what to stop doing.
   - `ticket-workflow watch resume <session>`: it is stuck in its window and a fresh start in the same conversation may free it.
     PR Watch closes it and starts it again, once; a second time it goes to Your call.
   - `ticket-workflow watch close <session> "<why>"`: nothing you can say helps; it needs your user (Your call). PR Watch ends it and
     sends its PR or ticket to Your call.
3. Stop. Your session ends after the move.

The sign `idle-open`: its turn ended with work open and no result. PR Watch already told it its open items once. Read
the log for why it stopped: `tell` it the next step when it only stopped early, `resume` when it is stuck in its window,
`close` when it waits for something only your user gives. A session that waits for PR Watch is no wait: tell it to
say its result and end.

## The job for a key

1. Run `ticket-workflow watch log <key>`. It prints the key's state, its last moves, what the read of the world found and the moves
   you may ask for.
2. Decide from that. Then run exactly one of these, with one line of why where it asks for one:
   - `ticket-workflow watch unblock <key>`: a PR Watch session (fix, conflict or check) sits in the PR's folder and its job is not
     this state. PR Watch closes it. Your user's own session is never closed.
   - `ticket-workflow watch give-up-rebase <key>`: a rebase is left stopped in the PR's folder and nothing works there. PR Watch
     gives it up.
   - `ticket-workflow watch review <key>`: a finding nobody can close keeps the PR in Fixing. PR Watch asks for one more review pass.
   - `ticket-workflow watch your-call <key> "<why>"`: none of these fits. The card goes to Your call, with your why.
   - `ticket-workflow watch note <key> "<why>"`: only when the key ends by itself (a check that still runs, a slow merge).
3. Stop. Your session ends after the move. A move that fails says why; then pick `your-call`.

## Gotchas

- A session that waits for your user's answer, or for a run it started, is not stuck: `note`.
- The same refused call again and again means a rule keeps stopping it: `tell` it the allowed way, else `close`.
- The why is one short plain line.
