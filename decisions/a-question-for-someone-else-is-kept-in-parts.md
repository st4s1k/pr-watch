---
name: a-question-for-someone-else-is-kept-in-parts
date: 2026-10-13
section: how-we-build
state: in force
---

# A question is kept in parts, listed at the top of My tickets as "Questions", and decided in the chat (2026-10-13, no others 2026-11-22).

A
session asks with `pr-watch-ctl.sh question <KEY> --for <role> --blocks <what|none> --file <json>` (pr-fix adds
`--pr <repo>#<PR>`). It gives the title, why, case, each rule with its link, today, the choices, its pick and why, and
what it checked. Each sentence is 25 words at most, else refused with why (`bin/tickets/questions.py`). "Questions for
others" shows them with Copy and Copy for Jira (rich text and plain) and the answer box with "Link to where it was
decided", which is needed. A decision is cited by its link. Only one that blocks stops its ticket. Its row "Waits for
a decision · <role>", My PRs' Ready point 5; one with `--blocks none` is built as the ticket says. The session never
writes Jira
for it. `dashboard_bytes` raised by the tour's stop. Why: the maintainer, 2026-10-13: "there may be discrepancies
found, inconsistencies, or missed stuff, clarifications for implementation, those allow the flow to stop and need a
place to easily view them and copy them for people who make the architectural or design decisions to decide".
Then (2026-11-11): Copy marks code names (a column, a table, a variable, a type) with backticks, so Slack shows
them as code. Copy for Jira stays as it is. Why: the maintainer typed "format code parts line var names with tilde
plz for slack" into the answer box, and at 11:09 picked "Yes, an item of its own" over the same for Jira too.
Queued app "Copy on a question for others marks code names for Slack" (queue baea83ea1).
Then (2026-11-11 11:24): the session that asks also writes one short message for the decider. It has at most 70
words, it is in the user's voice, and it ends in one yes or no ask on the pick. Copy copies that message, and the
row shows it as it will be sent. Copy for Jira keeps the full parts. A question without the message copies as
before. Why: the maintainer on the short Copy of a real question, "I can't send this to sam, it's too much text,
too much to get into, a bit more concise would be nice and less robotic/AI", then "make it a lesson for the
future", and "Yes, as proposed". Code can join the parts, and it cannot make them short or human.
Then (2026-11-11 11:28): the row shows one message in two lengths, Short and Long, picked by a switch on the box.
One Copy copies the formatted text that is shown. Long is the full parts as rich text. "Copy for Jira" and its wiki
form go, and the row names no Jira. This replaces "Copy for Jira keeps the full parts" above. Why: the maintainer on
the mockup, "short is not another alternative for jira, forget slack jira, just copy the formatted text, short/long
variants, there's no jira in this concept". Before that, 11:21: "I'd rather not see them at all honestly, I wanna
see the message formatted as it will be sent", so the row has no part labels (Why, Case, Rule 1).
Then (2026-11-11 11:43): the user can turn a blocking question into a note on its row. The session then goes on
with its pick. The decision is the user's own and needs no link. The message stays to copy as an FYI. A session
raises a note, not a blocking question, when the code already does what the ticket asks. An answered row's head
says "Answered", not "Blocks the build". Why: on API-8138 the two columns existed since V20260914, and the
maintainer had to pass their own decision as "their answer" with a Slack link: "if it's already there, should there
even be a question?", "need a way to do similar things in the app", "cause it currently blocks the build". Yes to
[question-chat-4], [question-chat-5] and [answer-box-look-10] at 11:43.
Then (2026-11-22) there are no others. A question is for you, the list is "Questions", and a row shows its title, what it blocks and one press. The press opens the chat with the question and its card as the first context. It is plain text, with no widget and no recommended-answer button, and you decide in words. A work session's own question on its card opens the chat the same way. A decision needs no link. This replaces the Thens of 2026-11-11 11:24 (the short message) and 11:28 (Short and Long), and the answer with a link. The Then of 11:43 holds, with the chat doing the press. Was: kept for a decider who is someone else, and answered with their link. Why: the maintainer, 2026-11-22 02:36, "there are no others, there's the app, and the user" and "user clicks on it, a chat window opens and user decides what to do with that information".

Then (2026-12-10, topic closed-ticket-questions): non-blocking Note rows in Questions also show a one-click close mark (×) beside Chat. You can dismiss a Note without a chat. Blocking rows stay chat-only. Why: clearing a Note took a chat turn while NeededCard let you dismiss in one click. The maintainer picked this in [closed-q-dismiss].
Then (2026-12-15): a round's questions in the chat get **Accept**, **Accept all**, **Undo** and a one-line answer, and the
round folds to a short summary once answered. This lifts the 2026-11-22 "no recommended-answer button"; the My tickets
card stays plain text. A reply typed in the chat sends the answers already accepted with it; one never sent is
never shown as answered. Why: the maintainer picked "go item 2" on the mockup on 2026-12-15.
