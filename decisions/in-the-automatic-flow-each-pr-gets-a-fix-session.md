---
name: in-the-automatic-flow-each-pr-gets-a-fix-session
date: 2026-10-16
section: product
state: in force
---

# In the automatic flow each PR gets a fix session of its own, named by its ticket; the ticket's session only builds.

While a story builds by itself, each PR of it is a ticket of its own for its sessions (kept under
"<repo>#<PR>"). See bin/fixsession.py and bin/ticketsession.py for the code. A story builds by itself when My
tickets' Build by itself is on and PR Watch's own session is on the story. Its findings, teammates' comments and
failing checks go to a fix session of that PR alone (pr-fix, in the PR's own worktree). Auto-fix starts it at once
once it has work, with no wait for a claim. It is named "<the PR's key> · Fixing #<PR>" ("ABC-121 · Fixing #199").
None of your sessions is picked for it, the story's implementing session neither. That session builds only: plan,
code, tests, ready PR, your answers. It hears one line each time a fix session of its story starts and pushes. It
hands each PR's rebase, test run and push to that PR's fix session with `change` (pr-implement's "Who you work
with"). The fix session's first prompt names the story's session it answers to. Once its PR is open, the
implementing session steps off the branch so the fix session can take it. Auto-fix steps a clean PR Watch worktree
off it itself (bin/devsession/branchholder.py), and never your checkout or a dirty one. The PR's merge or close ends
its fix session. A long wait (a CI run, a teammate, a rebase check) goes to a background agent (pr-fix,
pr-implement; Agent is on the fix session's list). So a message lands at once. PR Watch's messengers are named "PR
Watch · to <the key of the session told>". With Build by itself off, or outside the automatic flow, nothing changes.
The ticket's session gets them, and Auto-fix starts the ticket's session as before.
Why: the maintainer, 2026-10-16, on a story whose one session built the next subtask while it fixed five PRs. That
session missed their answer: "right now they all send prfix to the implementation session, not each own's sessions",
"this happens in automatic flow, when a whole ticket implements itself", "name sessions something explicit, like
review-API-4818 (the subtask), or give it a better prefix I don't care but this is the idea", and "implementation
just has to delegate better".
Then (2026-10-27) for state machine step 5 the story's session hands no rebase, test run or push to the fix session.
A conflict gets a conflict session, and PR Watch rebases and pushes. The maintainer: "Yes, PR Watch pushes", "A
conflict session replaces both".
Then (2026-10-27) for state machine step 5 part 1 it is named `fix-<ticket>-<repo>-<PR>` (`fix-ABC-121-api-199`),
the PR's own key; no key, no ticket part. The same name is its window and Claude's name, from the one name table
(`bin/sessions/`). The story's own session is `plan-<ticket>-<repo>` (`build-…` for a start after Build it). Started
again, it is round 2 (`-2`). A message for a PR goes to the session the table names for
it, never to one that only shares a name. A session under an old name keeps it until it ends. The maintainer: "Yes
to both" (a restarted fix session is round 2; old names stay until their sessions end).
Then (2026-11-04): names go from the widest scope to the narrowest, the stage last:
`<ticket>-<repo>-<PR>-<stage>`, round after it (`API-4790-accounts-171-fix`, `API-5212-orders-176-review-2`,
`API-4934-trading-plan`, `orders-202-mine`, `69a79bad-chat`). Each stage's session says its stage, so Build it
starts a `-build` session (the rule "Each kind of session has its own model and effort" below). No code reads a name.
What needs a session's repo reads its record. Old names stay; only a few ended sessions can start again under one.
Job ids in the state table stay kind first. Why: the maintainer, 2026-11-03 16:58: "session names should go
descending in scope <ticket>-<pr>-<state> like API-1234-accounts-123-conflict/review/fix/etc.", 17:00: "just like
iso time same logic ... easy to zone in on a specific session", and 2026-11-04 00:12: "every stage has a session,
and one session passes the result to the next, why not call things what they are?", then "yes, queue it".
Then (2026-10-28) for state machine step 5 part 2 a fix session stages and runs `fixes-staged` (`bin/apppush/`).
Once the review read it and all is settled, PR Watch folds it into the PR's one commit in its own clone. It pushes
with a lease on the head reviewed and posts the note and the drafted replies. No session gets a push word, and the
fixer's list has no `git commit` or `git push`. A lease refused (someone pushed meanwhile) overwrites nothing and
sends the PR back to In review. Ids that are not this PR's, sent with a change, are one line on the card, never a
wait. With one handed change open (h1), the change counts as its `settled`, so the push does not wait on h1
(Errors bba71dde22c4). One job holds a PR's branch at a time, in the order conflict, rebase, fixes, check, push
(`bin/branchhold/`). For a free branch, an earlier job that asked in the last 10 min goes first. The job that holds
it keeps it. A hold lapses after 60 min.
