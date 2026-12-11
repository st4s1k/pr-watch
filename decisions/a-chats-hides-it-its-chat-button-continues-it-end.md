---
name: a-chats-hides-it-its-chat-button-continues-it-end
date: 2026-10-24
section: how-we-build
state: in force
---

# A chat's × hides it; its button continues it; Clear is an icon that wipes the tab (2026-10-24, 2026-12-07).

× only
hides the chat. The part's chat button brings back the same chat with its thread, even after its session ended
(30 idle minutes or End chat session). The next message resumes the same Claude conversation (a new one with
the thread only when the resume fails). "End chat session", the app's small button left of ×, stops the session now;
once it is stopped the head shows × only. My tickets' New ticket chat keeps its own rule. End chat session closes
it. Why: the maintainer, "I want X to hide the chat, when I press chat button again I want to continue, end chat
should say End chat session to be more precise, and should be more than just a hyperlink I think", "Queue both"
(~/.pr-watch-dev/mockups/chat-session-end/chat-session-end.png).
Then (2026-11-22) Clear is a third button in the tab's head. It ends the session and starts a clean chat in the same tab, with only the app's basic context. The old thread is not shown in that tab. "+" in the tab strip opens another clean tab. My tickets' New ticket chat has no rule of its own, since it is a clean chat, and "End chat session" closes no tab. Was: Clear did not exist, and End chat session closed the New ticket chat. Why: the maintainer, 2026-11-22 02:56, "wipe in place, just like claude and all the other CLI/TUI interfaces, Jakob's law, user should already be familiar with that behavior".
Then (2026-12-07) the "End chat session" button is gone. Clear is an eraser icon in the pane's head, and its word shows on hover. A session ends by Clear, by 30 idle minutes or by closing the chat. Was: two word buttons, "End chat session" and "Clear". Why: the two did nearly the same and crowded the head row; the maintainer, 2026-12-07 13:10, "chat-buttons-1 your pick".
Then on 2026-12-11, sending `/exit` in the chat box stops the chat's session and keeps the thread, and sending `/clear` runs Clear. Neither command starts a session when none runs, and every other message that starts with `/` still goes to the session as text. Was: `/exit` and `/clear` went out as plain messages and started a session when none ran. Why: typing `/exit` started a fresh session instead of stopping one, and the maintainer picked "[chat-exit-1] Queue /exit and /clear" on 2026-12-11 11:40.
