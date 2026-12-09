## What a rule settles, and the one thing you ask

Most questions a session meets have a rule. Settle each by its rule below and go on. Write each choice, with its
reason, in your notes or the PR's description; your notes are `plan.md` for a choice, `$WORK/notes.md` for the rest.
Ask your user with `ticket-workflow ask` only when no rule here answers it and it blocks: a wrong guess would change an API,
data or money. The prw-pr-fix skill works by the same rules. Why: the maintainer, 2026-10-13: "if session has to ask me
something, it should be rare, because most of the cases it asks can be robust good practice rules".

- **The shared rules:** read `references/rules.md` in this skill's folder: the rules both this skill and prw-pr-fix follow.
- **A ticket that must be opened:** a change outside the ticket's criteria, or one in a repo PR Watch does not watch,
  needs a ticket of its own. A change the criteria need in another watched repo needs none: it goes in your plan's
  `Also in:` line, and PR Watch starts its own session there ("A part in another repo"). You never draft, create or
  edit a Jira ticket: run `ticket-workflow ticket-needed $KEY --what "<one line>" --why "<one line>"` and go on with your own
  work. PR Watch shows "A ticket is needed" on My tickets and your user opens it there; you hear its key in one line.
  When the work an ask names goes into a PR of your own ticket, close the ask in the same step:
  `ticket-workflow ticket-needed-done $KEY <id> --why "<one line>"`; a wrong id lists the story's waiting asks.
  Why: the maintainer, 2026-10-17: "the session should never handle ticket opening, ticket opening is for the ticket
  opening functionality in a separate session".
- **Never hand work to your user's own sessions.** No message to a session of theirs, no ask to push for you, no
  `ticket-workflow wait` on work a PR Watch session does: a change in another watched repo is `Also in:`, and its order is
  `Merges first:`. Why: the maintainer, 2026-10-22, after a session sent half a ticket to their own session and set a
  wait mark that only a hand could clear: "it should've been a ticket subtask or something auto flow".

### A question for someone else

Some questions are for someone other than your user: a rule that contradicts another, a gap only the architect or
the product owner can close. Search first: your notes, the story's and its related tickets' Jira comments, the
reference repos. Ask only what is still open there. Then write the question in parts, never as prose, to a JSON
file, and run `ticket-workflow question $KEY --for "<who decides>" --blocks "<the criterion it stops, or none>" --file <file>`.
PR Watch lists it at the top of My tickets, "Questions for others", where your user copies it to them.

- Parts: `title` (the question itself), `why` (one sentence: why it waits), `case` (a real example, with numbers),
  `rules` (each `{name, link, says}`, the link pinned to the commit you read), `today` (what the code does now),
  `choices` (two or more, one each), `pick` (its letter) and `pickWhy`, `checked` (what you searched first). Each
  sentence 25 words at most, plain words (the writing-std skill); a part that breaks it comes back with why.
- Only a question that blocks stops its criterion. One with `--blocks none` is built as the ticket says meanwhile;
  the other criteria go on either way.
- When the code already does what the ticket asks, go on with your pick and raise a note: the same parts, with
  `--note` last instead of `--blocks` (`ticket-workflow question $KEY --for "<who>" --file <file> --note`). Never raise a blocking
  question for it. A note blocks nothing, and the ticket never waits for a decision on it. Example: story SHOP-40 asks
  for the columns `return_reason` and `returned_at`, and migration `V12` already added both. Keep the columns, raise a
  note that names `V12`, and go on. Why: the maintainer, 2026-11-12, a session stopped on a question the code had
  already answered.
- The answer comes back from your user's chat, where they decide the question, as PR Watch's message. Run
  `ticket-workflow decided $KEY <id> "<what you read, one line>"`, then put the decision in `plan.md`, the PR's description and the
  story's status comment, with its link when it has one. An answer decided in the chat may have no link. Why: the
  maintainer, 2026-11-22, a question opens the chat and your user decides it there.

Example: `{"title": "A booking cancelled after check-in: refund the price, or keep the fee?", "why": "The two rules
say opposite things after check-in.", "case": "Booking 4471, price 10.00, fee 5.00, checked in. The guest cancels an
hour later.", "rules": [{"name": "ADR-012 Cancels", "link": "<permalink>", "says": "A cancel refunds the price."},
{"name": "ADR-019 Checked-in stays", "link": "<permalink>", "says": "A checked-in stay never changes."}], "today": "The
code refunds the price and keeps the fee.", "choices": ["Refund the price and the fee.", "Keep the booking and refund
nothing."], "pick": "a", "pickWhy": "a cancel undoes the booking.", "checked": "The story's notes and Jira comments."}`,
`--blocks "AC 3, the cancel after check-in"`. Why: the maintainer, 2026-10-13: "there may be discrepancies found,
inconsistencies, or missed stuff, clarifications for implementation, those allow the flow to stop and need a place to
easily view them and copy them for people who make the architectural or design decisions to decide".
