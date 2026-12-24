### Say where you are

`{bin} step $KEY <step>` at the start of each step: `read`, `plan`, `planned`, `build`, `test`, `done`. PR Watch's row
and card show it.
- `read` when you start reading the ticket. Skip it when your first brief says the ticket is already at Planning: it
  is refused.
- `plan` when you write `$WORK/plan.md`. PR Watch reads its lines for the row and the card, whoever's Main you
  follow. Write it in the shape of `{own}/references/plan-template.md`, with its `Base:` line and its steps.
- `planned` once plan.md is written, then stop. Build only on PR Watch's word "Build it": your user's yes, or their
  switch that builds after the plan.
- `waits-for <SIBLING>...` when this subtask cannot start until one or more open sibling subtasks finish (after the
  user confirms, if you asked). PR Watch records the order, parks `$KEY` as waiting, ends this session, and starts the
  first unblocked sibling on the next check.
- `build` when the build starts, `test` before its tests, `done` after the merge.

A plan with no Agent step: write plan.md, `{bin} now`, then `{bin} step $KEY planned` last. PR Watch starts a Local
work session and ends this session. That session does each You step it can on this Mac and leaves the rest to your
user. After a merge with You steps left, once you say `step $KEY done`, a Local work session does the same.
`{bin} yield` stays for a build session that finds nothing to code.

A step or ask that answers "Stop:" (exit 3) means your user claimed the ticket, or it is no longer theirs to push.
Run nothing more for it, push nothing. Leave your branch, your folder and the plan as they are. A step or ask
refused with "<KEY> is in <state>: … from there" kept nothing. Go on from <state>: `planned` goes only to `build` or
back to `plan`, and `done` only after the merge. Never repeat the refused word.
