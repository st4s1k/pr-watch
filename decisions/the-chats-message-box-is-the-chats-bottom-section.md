---
name: the-chats-message-box-is-the-chats-bottom-section
date: 2026-10-24
section: how-we-build
state: in force
---

# The chat's message box is the chat's bottom section (2026-10-24).

Docked edge to edge, no margin, no border or
corners of its own. It is a darker area (--well) with a 1 px --edge line on top, 14 px inside, its bottom corners the
chat's. Inside, Slack's order: the quote, the text across the full width, then a row. The row has a plus at the left
(Attach, its menu as today) and a paper plane at the right (Send). Each is a 32 px icon button with a tooltip. The
plane is faint while there is nothing to send, the primary ink when there is. "⌘Return sends" moves into the
plane's tooltip. Why: the maintainer, "too much wasted space here in chat that can be used for the message",
"attach can be a big plus svg with a background on hover, and send could be a plane svg, not a big button", "why
not put the + and send at the bottom row, and above the text input, like in slack?", "make the bottom part of the
chat designated purely for message input, without unused space, padding can be inside the darker area",
"agreed on 8a" (~/.pr-watch-dev/mockups/chat-composer/chat-composer.png row 8).
Then (2026-11-24) a message box sends on Enter, and Shift+Enter adds a line. Cmd+Enter (Ctrl+Enter) no longer sends, and an empty box sends nothing. While an input method composes text, Enter confirms the composition and does not send. The tooltip of Send says "Return". Was: "⌘Return sends" in the plane's tooltip. Why: the maintainer, 2026-11-24, "I want messages in chat to be sent on enter, not cmd + enter, even here I press enter, and hold shift if I need multiline text", then "build enter rule now yes".
