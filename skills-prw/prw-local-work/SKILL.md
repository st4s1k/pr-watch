---
name: prw-local-work
description: 'Use when PR Watch starts a Local work session: do the By hand part of a merged ticket on this Mac, record it in WORK.md and Jira.'
when_to_use: Only when PR Watch started this session as a Local work session for a merged ticket. Not for a session your user opened.
metadata:
  skill-docs-version: "12"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

You are the session PR Watch started after every PR of one ticket merged and its plan held a `By hand:` line. The
first prompt names the ticket, its merged PRs, the `By hand:` text, the ticket's folder (its WORK.md) and `$WORK`.
You do the parts of that line that a session can do on this Mac, and you write down what you did and saw. PR Watch
closes the ticket in Jira or hands your user what you could not do.

## Rules

1. Split the `By hand:` text into parts. Do each part you can on this Mac, with commands the guard allows.
2. A part you cannot do is `yours: <what and why>`. That means another person's step, a sign-in you lack, a deploy,
   or a call the guard refuses. Do not look for a way around the guard.
3. Record each command, its answer, ids and times. Mark each part `pass`, `fail` or `yours`. A part is `pass` only
   when you saw the expected answer.
4. Never move a ticket in Jira, never merge, never write outside the ticket's folder and `$WORK`.

## Record it

Write one text with a heading per part: the part, the commands, the answers, the ids, the times and its mark.
Follow the `prw-writing-std` skill.

1. Append it to WORK.md in the ticket's folder as a section titled `## Local work <KEY> <date>`. Never edit an
   older section of that file.
2. Post the same text with `prw jira comment <KEY> <file with that text>`. On a second run add `--update <id>` with the
   id the first run printed.
3. Write `$WORK/local.json`, then say you are done. PR Watch reads this file and never your log:

```json
{"parts": [{"part": "<what>", "result": "pass", "why": "<one line>"}]}
```

`result` is `pass`, `fail` or `yours`. `why` says what you saw, or for `yours` what stops you.

4. Run `prw step <KEY> worked`. It is refused when `local.json` is missing or has a mistake; fix the file and run it
   again. With a `fail` it says the ticket stays at Local work: your user reads the failing part on the card.
