---
name: your-answer-leaves-the-cards-box-at-once-the-box
date: 2026-10-13
section: product
state: in force
---

# Your answer is typed in the chat, and the box takes a pasted thread (2026-10-13, chat 2026-11-22).

On ⌘Return or Send the box goes, and the
card says "Your answer: <text> · sending…". Then it shows the server's line, which is the text alone, or "· approve it
in its session" while Claude Code holds it. One refused brings the box back with your words in it and the reason under
it, in red. The box is the one of "Questions for others" (mockups/decisions-needed, `ui/answerbox/`). It grows up to
about 12 lines, then scrolls. Return adds a line. It takes up to 20000 characters (`bin/tickets/answer.py`). One over
2000 goes to the session as `answer.md` in the ticket's folder, its path in the message. That is because the
messenger's model copies a message by hand within 120 s.
Why: the maintainer, 2026-10-13: "after I send an answer with enter to a ticket building session, the input box
doesn't go away and the send is disabled, it's unclear what happened, maybe it should disappear as soon as it is
sent?", and "I might write by hand, or copy a jira or slack thread of comments".
Then (2026-11-22) the card has no answer box. You type the answer in the chat's box, which takes a pasted thread as a row. A text over 2000 characters still reaches the session as `answer.md` in the ticket's folder, with its path in the message. Was: the card's box went at once and the card said "Your answer: <text> · sending…". Why: the maintainer, 2026-11-22 02:58, "a question is text".
Then (2026-11-24) the box sends on Enter, and Shift+Enter adds a line. Cmd+Enter (Ctrl+Enter) no longer sends, and an empty box sends nothing. While an input method composes text, Enter confirms the composition and does not send. Was: ⌘Return sent and Return added a line. Why: the maintainer, 2026-11-24, "I want messages in chat to be sent on enter, not cmd + enter, even here I press enter, and hold shift if I need multiline text", then "build enter rule now yes".
