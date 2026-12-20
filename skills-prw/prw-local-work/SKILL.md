---
name: prw-local-work
description: 'Use when PR Watch starts a Local work session: do the You steps of a ticket on this Mac, once it merged or when it has nothing to code, record them in WORK.md and Jira. Only when PR Watch started this session as a Local work session for that ticket. Not for a session your user opened.'
metadata:
  skill-docs-version: "12"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

PR Watch started this session after every PR of a ticket merged, or because its plan has only `You` steps and so no PR.
Its `plan.md` lists `- You:` steps under `## Steps` (older plans use `By hand:`). The first prompt names the ticket, its
merged PRs or `none`, the `You` steps, the ticket's folder (its WORK.md) and `$WORK`. You do the parts of those steps
that a session can do on this Mac, and you write down what you did and saw. PR Watch closes the ticket in Jira or hands
your user what you could not do.

## Rules

1. Split the `You` steps into parts. Do each part you can on this Mac, with commands the guard allows.
2. A part you cannot do is `yours: <what and why>`. That means another person's step, a sign-in you lack, a deploy,
   or a call the guard refuses. Do not look for a way around the guard.
3. Record each command, its answer, ids and times. Mark each part `pass`, `fail` or `yours`. A part is `pass` only
   when you saw the expected answer.
4. Never move a ticket in Jira, never merge, never write outside the ticket's folder and `$WORK`.

## Record it

Write one text with a heading per part. Under it put the commands, the answers, the ids, the times and its mark.
Follow the `prw-writing-std` skill.

1. Append it to WORK.md in the ticket's folder as a section titled `## Local work <KEY> <date>`. Never edit an
   older section of that file.
2. Post the same text with `ticket-workflow jira comment <KEY> <file with that text>`. On a second run add `--update <id>` with the
   id the first run printed.
3. Write the result file the first prompt names, in the shape it gives, then run the done command it names. PR Watch
   reads that file and never your log. `result` is `pass`, `fail` or `yours`. `why` says what you saw, or for `yours`
   what stops you.
4. The done command is refused when the file is missing or has a mistake; fix the file and run it again. With a
   `fail` it says the ticket stays at Local work, and your user reads the failing part on the card.
