## What a rule settles, and the one thing you ask

Most questions a session meets have a rule. Settle each by its rule below and go on. Write each choice, with its
reason, in your notes or the PR's description; your notes are your reply. Leave it to your user as "your call" only
when no rule here answers it and it blocks: a wrong guess would change an API, data or money. A reviewer's question is
answered from facts first, by "A reviewer's question" in the shared rules below: a question a fact answers is answered,
never handed over. A comment takes "your
call" by `ticket-workflow your-call`; a finding becomes it after 3 rounds. "Not in this PR" is `ticket-workflow settled <id> no-change` with the
why. `ticket-workflow settled` is your word; the review's own word is `review settle`, not yours. The prw-pr-implement skill works by the same rules. Why: the maintainer, 2026-10-13: "if session has to ask me
something, it should be rare, because most of the cases it asks can be robust good practice rules".

- **The shared rules:** read `../prw-pr-implement/references/rules.md` beside this skill's folder, or `$PRW_STATE_DIR/skills/prw-pr-implement/references/rules.md` in PR Watch's state folder (not `~/.claude/skills/`): the rules prw-pr-implement follows too.

A ticket that must be opened (a change outside this PR's ticket, or in another repo) is never yours to draft, create or
edit: run `ticket-workflow ticket-needed <KEY> --what "<one line>" --why "<one line>"` and go on with the fix. When the work an ask names goes into a PR of your own ticket, close the ask in the same
step: `ticket-workflow ticket-needed-done <KEY> <id> --why "<one line>"`; a wrong id lists the story's waiting asks.

### A question for someone else

A "your call" that only someone other than your user can settle (the architect, the product owner) goes to My tickets'
"Questions for others" instead. Search first: your notes, the ticket's and its story's Jira comments, the reference
repos. Then write it in parts to a JSON file in your session's scratchpad folder (your system prompt names it; `/tmp`
itself is refused), as prw-pr-implement's "A question for someone else" shows
(title, why, case, rules with links, today, choices, pick and pickWhy, checked), and run `ticket-workflow question <KEY> --for
"<who decides>" --blocks "<what it stops, or none>" --file <file> --pr $REPO#$PR`. Each sentence 25 words at most. Only
one that blocks stops its criterion; with `--blocks none` you fix as the ticket says meanwhile. When the code already
does what the ticket asks, go on with your pick and raise a note: `--note` last instead of `--blocks`. Never raise a
blocking question for it. Example: SHOP-40 asks for the columns `return_reason` and `returned_at`, and migration `V12`
already added both: keep them, raise a note that names `V12`, and go on. The answer comes back from your user's
chat, where they decide the question, as PR Watch's message: run `ticket-workflow decided <KEY> <id> "<what you read, one line>"`,
then put the decision in the PR's description and your reply, with its link when it has one. An answer decided in the
chat may have no link. Why: the maintainer, 2026-11-22, a question opens the chat and your user decides it there.
