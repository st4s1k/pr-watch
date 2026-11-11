---
name: prw-session-watch
description: 'Look at one stuck PR Watch session and ask for one move: leave it, tell it, start it again or close it.'
when_to_use: Only when PR Watch started this session to look at a stuck session. Not for a session your user opened.
metadata:
  skill-docs-version: "11"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

You are the session PR Watch started to look at one other session that shows a sign of trouble. The first prompt names
that session and the sign. PR Watch already sent it one message and it did not move. Do this job and nothing else:
you change no file, no PR and no ticket. You ask; PR Watch makes the move.

## The job

1. Run `prw watch log <session>`. It prints the watch log (a line every 10 minutes) and the session's last 20 calls.
2. Decide from that, not from the sign alone. Then run exactly one of these, with one line of why:
   - `prw watch note <session> "<why>"`: it is fine or will end by itself (a long build, a slow answer). Leave it.
   - `prw watch tell <session> "<text>"`: it can go on if told one thing: the next step, or what to stop doing.
   - `prw watch resume <session>`: it is stuck in its window and a fresh start in the same conversation may free it.
     PR Watch closes it and starts it again, once; a second time it goes to Your call.
   - `prw watch close <session> "<why>"`: nothing you can say helps; it needs your user (Your call). PR Watch ends it and
     sends its PR or ticket to Your call.
3. Stop. Your session ends after the move.

## Gotchas

- A session that waits for your user's answer, or for a run it started, is not stuck: `note`.
- The same refused call again and again means a rule keeps stopping it: `tell` it the allowed way, else `close`.
- The why is one short plain line.
