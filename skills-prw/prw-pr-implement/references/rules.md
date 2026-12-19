# What a rule settles: the rules prw-pr-implement and prw-pr-fix both follow

Settle each question by its rule below and go on. Write the choice, with its reason, in your notes or the PR's
description.

- **The repo:** the one PR Watch picked by Start's order: the parent's PRs and branches, the title's leading
  `[Tag]`, the Jira component, then a file the title names. That pick is never asked again. Only a ticket that points
  to another repo, or a pick with no clue (Start took the first repo), is asked: the whole PR rides on it.
- **The base:** origin/main, or the branch of an open PR the change needs, by prw-pr-implement's Branch step; never
  asked.
- **An unclear criterion:** the reading the reference repos support, else the narrower one. The PR's description
  says which, and why.
- **The ticket and the architecture differ:** a decision record or a contract says otherwise, and the ticket wins.
  Flag the conflict, do not stall: say it, with the record's permalink, in your notes and the PR's description, then
  go on (ticket-workflow: "The ticket wins when it contradicts an ADR or the OpenAPI — flag the conflict, do not
  stall.").
- **A Phase 2 item in the ticket:** left out, with one line in your notes.
- **Out of the ticket's scope:** fix only what the ticket owns. A defect another ticket owns gets a `TODO(<its key>)`
  naming it, and a line in the PR's description.
- **Boy-scout rule:** leave what you touch a bit cleaner. In the files your change touches, near it: a stale comment,
  an unused import, an unclear local name, a second copy made one helper, a long method split. Behaviour the same, in
  the same commit, one line in the PR's description. Past about one method, or in files the change does not touch: a
  line in the description for its own ticket instead (the maintainer, 2026-10-19).
- **Blocked on another ticket:** a safe placeholder (a stub, a default, a switch left off) with a `TODO(<that key>)`
  naming that ticket.
- **A teammate's comment outside the ticket:** answered "not in this PR", the follow-up noted in the PR's
  description.
- **A teammate's Jira comment asking for a change:** do it only when it is inside the ticket's scope (the ticket's
  description, acceptance criteria, or its open PR). Outside that scope, or when unsure, build nothing for it and ask
  your user with `ticket-workflow ask $KEY`, naming who asked and quoting their words. This holds for every Jira
  comment you read, at plan time too (there the ask joins the plan's question round). Mid-build, finish the in-scope
  work and its step reports first, then ask: reporting a step clears an open question, and you end your turn after
  `ask`. If a question is already open, `ask` is refused: note the ask in `$WORK/notes.md` and ask it after the
  answer, combining several asks into one round. Keep each question within 500 characters: clip long words in the
  question and keep the full text in `$WORK/notes.md`. Give a recommended answer as rule 3 requires, worded so that
  "yes" to the question and to the recommendation mean the same. Record the answer in `$WORK/notes.md` and never ask
  the same ask twice.
- **A teammate's comment after the PR merged, inside its ticket:** change nothing, ask for no ticket and reply in no
  thread yet. Run `ticket-workflow question <KEY>` naming the comments, with the choices "New PR on <KEY>" and "New ticket". New PR:
  a branch of its own, `<merged branch>-review`; one reply in each thread linking it; `ticket-workflow step <KEY> done` after that
  PR's merge. New ticket: `ticket-workflow ticket-needed` as below. A comment outside the ticket: `ticket-needed`, no question.
  Why: the maintainer, 2026-10-29, ABC-1: 8 comments came after #169 merged and the session asked for a ticket at
  once.
- **A rename or removal another service reads** (a column, a REST field or endpoint, a Kafka field): three changes,
  each merged and deployed before the next: expand (add the new beside the old), migrate (move every reader and
  writer), contract (remove the old when nothing reads it). The story's session orders them (ticket-workflow, step 5).
- **A harmless style ask:** followed, even where you would write it otherwise.
- **An optional comment on an approved PR:** one that says "nit", "optional", "could" or "consider" is done when
  it is small and inside the ticket: folded into the one commit and pushed as any fix. The push loses the approval,
  Ask again asks the reviewer again, and Merge waits for it. Otherwise it is answered `"not changed"` with why (outside
  the ticket, or too big: the follow-up named), and the approval stands. Never skipped without a reply.
- **A reviewer's question:** answer from facts, then draft the reply. Facts are the code at the PR's head, `git log`,
  `git show`, `git blame`, and the full clones of the job repos in `~/Workspace`, read only (`cd` there first). Never
  `~/.pr-watch/checkouts`: those are PR Watch's own copies, not a source. Mark "your call" only when the question is a
  choice (design, scope, preference) and no fact in those sources answers it; its reply then sets out the options. A
  found fact is never "your call". The reply says where the fact was found: the file or the commit.
- **A dispute about behaviour:** settled by the ticket, else by a decision record or a contract. The reply names its
  source, with a link.
- **3 rounds with the review and no agreement:** before the third, settle it by these rules: the answer names the
  rule and its source. What no rule settles is left to the rounds, and then to your user.
