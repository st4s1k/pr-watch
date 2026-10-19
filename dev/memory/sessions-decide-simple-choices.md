---
name: sessions-decide-simple-choices
description: "PR Watch's sessions (and their skills) decide choices the code answers; ask the maintainer only what only they know"
metadata:
  node_type: memory
  type: feedback
  originSessionId: e6cf8865-9518-457f-9361-c1c55e7b8b64
  modified: 2026-10-13T12:02:24.759Z
---

A choice the ticket, code or repos answer is the session's to make, not a question for the maintainer. Example: base
on main or stack on an open PR → "does it depend on 197? if yes then branch, I shouldn't be telling it that"
(2026-10-13, API-4900).

**Why:** every question stops an unattended session and costs the maintainer a context switch for nothing.

**How to apply:** when writing pr-implement/pr-fix rules or relaying a session's question, first check if a rule
answers it; if so, decide, write the rule into the skill, and don't pass the question on. Same for me: don't relay
such questions as "your call". See [[settle-before-queue]] for what does need a yes (looks and behaviour).

Same day, the other side: I wrote "stack on #197, do not ask again" into API-4900's notes on a session's claim I
never checked (main already had the test), and #199 opened on the wrong base. Check the fact before handing a
decision down, write its reason with it, and never write "do not ask" over a fact the session can check itself.

Same rule for my own questions (2026-10-15, on the ticket-states spec): "Does your Jira have an In Review status?" got
"that is a stupid question, it should be ... checked in jira", and guessed time limits got "it is the first time I
hear about them". A fact Jira, GitHub or the logs hold is read there (jira-ticket's credentials, the project's
statuses and its changelog), and a number nobody measured is never offered as a question: measure it or leave it out.
Check a spec or a subagent's questions before relaying them.

Again 2026-10-19 (#108/#109 rebase): I asked "which session owns #109's move?" twice. [[github-side-split]] answers it:
PR Watch skipped the PR → the session that can rebase does it. The maintainer: "is that decision a coin flip, why do
you keep asking me?" Before any "which session / who does it" question, check the split and the sessions' rights,
then decide and send the order myself.
