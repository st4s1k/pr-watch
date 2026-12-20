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
Why: on 2026-10-13, the maintainer reported that sending left the box visible with Send disabled. They noted answers might be typed or pasted from Jira or Slack.
Then (2026-11-22) the card has no answer box. You type the answer in the chat's box, which takes a pasted thread as a row. A text over 2000 characters still reaches the session as `answer.md` in the ticket's folder, with its path in the message. Was: the card's box went at once and the card said "Your answer: <text> · sending…". Why: on 2026-11-22, the maintainer kept questions as plain text.
Then (2026-11-24) the box sends on Enter, and Shift+Enter adds a line. Cmd+Enter (Ctrl+Enter) no longer sends, and an empty box sends nothing. While an input method composes text, Enter confirms the composition and does not send. Was: ⌘Return sent and Return added a line. Why: on 2026-11-24, the maintainer asked for chat messages to send on Enter with Shift+Enter for multiline text, and approved building it right away.
