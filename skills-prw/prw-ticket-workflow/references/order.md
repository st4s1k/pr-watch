## 5. Decide the order of the subtasks

*Sort the subtasks by what each needs to exist first, not by their Jira numbers.*

**Do this before writing any plan. The subtask numbers are not the build order.** Jira numbers them
in the order somebody wrote them down, which is usually the order of the *flow*, not the order the
code can be built in.

Sort them by what each one needs to already exist:

- **What everything else calls goes first** — the migration, the new columns, the port methods, the
  shared record. A consumer with nothing to call is not a working subtask.
- **Tests go last**, unless a test is the only way to prove the thing under test.
- **Two kinds of blocker, and only one blocks us.** A **code blocker** means this service cannot be built without it:
  a schema version not yet released, a port or column another subtask owns. It stops the subtask. A **flow blocker**
  (system blocker) means the code is complete, but the end-to-end flow works only once another service catches up,
  such as another service starting to send a field. It stops nothing here: build it, test it, merge it, and the flow
  starts working when the other side ships. Put only code blockers in `WORK.md`'s blocker section and in "blocked by"
  lines. A flow blocker is one heads-up line, in the PR and to the other team.
  **Schema first is how a team unblocks consumers.** The producing service releases the event schema before the code
  that fills it, so that consumers can build at once. Once the schema version is released, the consumer has no code
  blocker left. Pin it and build.
  **"Released" means published and registered.** A schema or a library counts as released only when it is published
  in the package registry and registered in the schema registry (the dev environment part of `TEAM.md` names both). A
  merged PR is not enough: check both at the source before you pin it or tell anyone it is released.
- **A subtask with no Agent step** (a walk or a check by hand) lists only `- You: <what>` steps. At `ticket-workflow step <KEY> planned`, PR Watch starts a Local work session to do each part it can on this Mac and leaves only the rest to the user; nothing is built. A subtask with code
  and a part by hand lists both `- Agent:` and `- You:` steps: it is built as always. After its merge a Local work session does each part it can on this Mac and
  records it in Jira and WORK.md; only a part it cannot do goes to Pending as your user's own task.
- **A blocked subtask does not stop the others.** Look for the parts that are unblocked whatever the
  answer turns out to be, and do those now.
- **Check the assignee on every subtask in the dependency chain, including the parent story's.**
  A subtask assigned to someone else is never absorbed into our work, not even when it is the thing
  blocking us and not even when it is small. Blocked on a colleague means tell them what we need from their piece and
  wait — taking it over duplicates their branch and their PR.
- **An unassigned infrastructure subtask: ours only when it changes the repo.** One that changes files in the repo is
  ours: assign it to the user and do it. One that changes the environment, not the repo (a pipeline setting, a
  cloud resource, a secret), is left as it is: no assign, no move, no work. Why: the user's rule for the team's
  infrastructure subtasks.
- **A subtask that only adds a caller waits** for the thing it calls.
- **A change to what another service or a running copy reads goes in three steps:** a database column, a REST field
  or endpoint, a Kafka message field. Each step is merged and deployed before the next. Expand: add the new beside
  the old. Migrate: move every reader and writer to the new. Contract: remove the old only when nothing reads it.
  Services deploy one by one, so a rename in one step breaks the service that still reads the old name. The schema
  registry already guards Kafka messages; the steps matter most for columns and REST.

Write the chosen order in `WORK.md` with one line of why for each, especially where it differs from
the numbering. Then work them one at a time in that order. Typical case: the consumer is numbered before the state
machine, but the state machine carries the migration and the write path the consumer routes into, so it goes first.

If PR Watch started this subtask out of order and it must wait for one or more open sibling subtasks (after the user
confirms, if you asked), run `ticket-workflow step <KEY> waits-for <SIBLING>...` rather than writing only to `notes.md`
and idling. PR Watch records the dependency, moves `<KEY>` to waiting, ends this session, and starts the unblocked
sibling next.
