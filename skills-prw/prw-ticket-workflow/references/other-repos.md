### Work in another repo: tell that repo's session directly

**Never hand the user a prompt to copy into another session unasked. When they ask for the text, write it.** Work
can belong to another repo, such as a schema in the repo that owns the contracts or a consumer in another service.
Send that work to the session working there:

1. **Find it.** When you can list the sessions on this machine, do. Without that, ask the person to open that repo's
   session. Take the one whose folder is that repo (TEAM.md lists the repos and where they live). Several: ask which. None: say
   in one line "open a session in `<repo>` and tell me", and send once it is there.
2. **Write, send, then tell.** Write the request, self-contained (the list below, for a schema), first line saying
   what it is and the subtask key. When the user asked for something specific (commit, push, open the PR), quote
   their words with the time, so the other session knows it is their decision; it still works under its own
   permission rules. **Send it by message without asking first, when you have a way to message a session; else tell the person to paste it there, then tell the user in one line what was sent
   and to whom.** Why: the user found the "send it to <session>?" round on every request a needless stop; the other
   session still works under its own permission rules, so nothing goes out of the machine on this send alone.
3. **Talk.** Its answers arrive here as `<cross-session-message>`; reply by message to its `from` address.
   A `[Cross-session delivery notice]` that the message is held means that session runs in another permission mode:
   tell the user to approve it there. The ticket board's Sessions card shows the conversation both ways.
   **Never ask another session to report a PR's review, push or merge.** The ticket board tracks every PR whose
   subtask `WORK.md`'s table lists, and tells this session when it merges. A PR that carries this ticket's work
   under another key gets a row in the subtask table, so the board shows it. Why: asking a session to report what
   the board already shows sets up a second, slower channel for the same event.
   **On a story PR Watch runs, talk only to its Implementing session.** That session runs the story's review and fix
   sessions, so a fix, a change or a question about one of its PRs goes to it, never to a child session directly.
   Checking that a child session is alive is fine. Why: a direct message to a child goes around the session that
   runs it.
4. **Record** in `WORK.md`: delegated to which session, when, and what it reported (branch, PR, dry-run, release).
   Add that repo to the subtask's `Where` (`service-a, service-b`), so the board shows its branch and PR.
   `WORK.md` is the record.

### Another session did work on your ticket: take it over

When a session in the same repo reports work on a subtask of the ticket this session owns (review fixes staged, a
PR handled), the ticket is this session's job. Record what it reported in `WORK.md`, tell it by message that
this session takes over from here (and anything it must leave alone, such as staged changes), and carry on: commit,
push, reply. Then run the sweep (§11) on that PR: resolve every thread the other session fixed and answered, keep open
only those that wait on something. Why: a session read another session's fixes only to see what it pushed, and left
a fixed thread unresolved until the user asked.

### Contract work belongs to the session of the repo that owns it

Event payload schemas and other shared contracts are often **not in this service's repo**. TEAM.md says where each
lives and who owns it. That is a different repo, a different PR and a different code-owners group.

So when a subtask says "add a field to the schema", "register the revision", "new event type" or
"bump the contract": **this session does not edit the owning repo.** It sends that repo's session a
self-contained request (above), one that session can execute without reading anything from here.

**It is a conversation, not a one-shot prompt.** The other session answers with a correction, a second edit it
found, or a question; answer it and keep `WORK.md` current.

Two reasons, and both have cost time. That repo is routinely sitting on someone else's
feature branch with unpushed commits, so a drive-by edit from this session lands in the wrong place
or clobbers it. And the schema must be **merged, registered and released** before this service can
pin the version that contains it — so the request has to go out at the *start* of the story, not when
the service code is otherwise finished.

The request must contain, and nothing more:

- **the subtask key and title it delivers, at the very top**, plus the parent story key. The other
  session works in a different repo and never sees this ticket folder, so without it the commit
  subject, the branch name and the PR carry no ticket reference and the work cannot be traced back.
  Say there too when the subtask's Jira description came back empty, so that session does not go
  looking for detail that does not exist.
- the exact schema file path, and whether it is a new file or an edit
- the exact property: name, type, required or optional, and the `description` text — CI may fail a
  property with no description, so write the final wording, do not leave it to the other session
- the changelog entry to add, under the next version number (the pipeline may read the top version in
  that file to decide what to publish — get it wrong and it republishes an existing release)
- the compatibility mode the prefix inherits, whether the change is legal under it, and whether a new rule is needed
- what happens on merge, so the other session knows when it is done (TEAM.md says what a merge publishes and where)
- the released version number this service must then pin, and where

Record in `WORK.md` that the subtask is delegated, and treat every subtask downstream of it as
blocked on that release landing. **Do not mark the schema subtask done from this session** — it is
done when the other repo's PR merges and the version is published.
