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
for it. `dashboard_bytes` raised by the tour's stop. Why: on 2026-10-13, the maintainer noted that discrepancies and implementation questions should pause the flow and stay easy to view and copy for deciders.
Then (2026-11-11): Copy marks code names (a column, a table, a variable, a type) with backticks, so Slack shows
them as code. Copy for Jira stays as it is. Why: on 2026-11-11, the maintainer asked to format code names in backticks for Slack. At 11:09 they picked a separate item over changing Copy for Jira.
Queued app "Copy on a question for others marks code names for Slack" (queue baea83ea1).
Then (2026-11-11 11:24): the session that asks also writes one short message for the decider. It has at most 70
words, it is in the user's voice, and it ends in one yes or no ask on the pick. Copy copies that message, and the
row shows it as it will be sent. Copy for Jira keeps the full parts. A question without the message copies as
before. Why: on a real question's short Copy, the maintainer found it too long and robotic to send to a teammate. They asked to make it a lesson and approved the proposal. Code can join the parts, and it cannot make them short or human.
Then (2026-11-11 11:28): the row shows one message in two lengths, Short and Long, picked by a switch on the box.
One Copy copies the formatted text that is shown. Long is the full parts as rich text. "Copy for Jira" and its wiki
form go, and the row names no Jira. This replaces "Copy for Jira keeps the full parts" above. Why: on the mockup, the maintainer removed Jira from the concept and asked to copy the formatted text in short or long form. Earlier at 11:21, they asked to see the message formatted as it will be sent. The row therefore drops part labels (Why, Case, Rule 1).
Then (2026-11-11 11:43): the user can turn a blocking question into a note on its row. The session then goes on
with its pick. The decision is the user's own and needs no link. The message stays to copy as an FYI. A session
raises a note, not a blocking question, when the code already does what the ticket asks. An answered row's head
says "Answered", not "Blocks the build". Why: on API-8138 the two columns existed since V20260914. The maintainer had to enter their own decision as another person's answer with a Slack link. They asked why a resolved item still blocked the build and approved [question-chat-4], [question-chat-5], and [answer-box-look-10] at 11:43.
Then (2026-11-22) there are no others. A question is for you, the list is "Questions", and a row shows its title, what it blocks and one press. The press opens the chat with the question and its card as the first context. It is plain text, with no widget and no recommended-answer button, and you decide in words. A work session's own question on its card opens the chat the same way. A decision needs no link. This replaces the Thens of 2026-11-11 11:24 (the short message) and 11:28 (Short and Long), and the answer with a link. The Then of 11:43 holds, with the chat doing the press. Was: kept for a decider who is someone else, and answered with their link. Why: on 2026-11-22 at 02:36, the maintainer noted only the app and the user exist. Clicking a row opens a chat where the user decides.

Then (2026-12-10, topic closed-ticket-questions): non-blocking Note rows in Questions also show a one-click close mark (×) beside Chat. You can dismiss a Note without a chat. Blocking rows stay chat-only. Why: clearing a Note took a chat turn while NeededCard let you dismiss in one click. The maintainer picked this in [closed-q-dismiss].
Then (2026-12-15): a round's questions in the chat get **Accept**, **Accept all**, **Undo** and a one-line answer. The
round folds to a short summary once answered. This lifts the 2026-11-22 "no recommended-answer button"; the My tickets
card stays plain text. A reply typed in the chat sends the answers already accepted with it; one never sent is
never shown as answered. Why: the maintainer picked option 2 on the mockup on 2026-12-15.

Then (2026-12-24): a Question card on My tickets and Detail also shows **Accept recommended** beside Chat. It appears
when every open question in the round has a recommended answer, and one press accepts and sends them without opening
Chat. Why: on 2026-12-24, a recommended answer with only a Chat button looked unclear, so the maintainer picked adding
one-click acceptance on the card too.
