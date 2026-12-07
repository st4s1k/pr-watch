---
name: you-talk-to-a-part-of-the-app-through-its-chat-the
date: 2026-10-21
section: how-we-build
state: in force
---

# You talk to the app through one chat, docked on the right of the window with a tab per chat; the app gives that chat's session tools to do what you ask there. A chat differs only by its first context (2026-10-21, one chat 2026-11-22).

One chat feature (`bin/chat/`,
`dashboard/ui/chat/`) does what every chat needs. That is the thread, its own session started on open and ended on
close or after 30 idle minutes. The session is kept under `<state_dir>/chats/<id>/`, so a restart or the phone shows
the same chat. It also covers the usage hold and the box. A use gives only its `Spec` in code (its skill and model
row, its context, its tools, its view, its buttons, its first message). It is never a setting. The session shows
messages only through a fixed list of tools. These are `say`, `ask`, `changed`, `working` in every chat, and the
kinds the spec adds. Any other kind is refused (`pr-watch-ctl.sh chat`, exit 2). It may run no other word of the
command. Later chats (a PR's card, Settings, Questions for others)
are new specs, not new chats. The maintainer, 2026-10-17: "it's basically user communicating with parts of the app
and the app should provide tools for the sessions to act upon user's wishes"; and "chat will be a popular feature in
our app and it should be a configurable and reusable component … should accept args or something to adjust for a
specific usecase in the app, not configurable by me, like a template design pattern". 2026-10-20, of the look in
`mockups/chat-part2`: "it all happens in the chat", "a deterministic list of tools the session can use to display
the message", then "lgtm for now".
Then (2026-10-27) a session a chat asked may post `say` in that chat while its ask is open. Every chat's session
runs on the new "Chat" model row ("A chat has its own session; it reads its card's sessions and messages them only
through PR Watch", 2026-10-27).
Then (2026-11-11 11:50): an opened "Questions for others" row has a Chat button. It opens the ticket's chat with
the question named. The chat tells the session that asked, and that session asks again with
`prw question --replaces <id>`. The new question takes the old row's place and the old one stays kept. With the
session gone the chat rewrites nothing. Why: the maintainer typed a format wish into "Their answer", then asked
"there is no way to chat about the message?" and "need a way to do similar things in the app". "rest ok" to
[question-chat-1] to [question-chat-3].
Then (2026-11-11 12:50): the button names the question by a quote above the chat box, as Ask does, and no `about`
argument is used. After a rewrite the row keeps its age and place, stays open, and shows one quiet line, "Asked
again today at 12:14." A question with an unread answer is not replaced. When the new words ask something else,
the chat says to send the message again. Why: an open chat never reads `about`, no screen shows the first
wording, and the old age alone would hide that the words changed. The maintainer, 12:47: "Idk, you decide think
well with one of our fable workers"; decided by the dev chat after a second read, [question-chat-9] to
[question-chat-11].
Then (2026-11-12): the one chat part also owns attachments, and the answer boxes share them. Pasted text becomes a
row when it has a line break or is over 200 characters. Was: over 500, a number that lived only in code. A pasted
clipboard picture and a dropped file become rows, as a picked file does. A picture shows as a thumbnail, in the box
and in the sent message; a click opens it as a full-screen popup over the page. A message sent while a session's
question is open keeps its texts and files. The answer boxes (the card's answer, "Questions for others", the answer
round) take a picture and a file by the same shared code, never a second copy. Why: the maintainer, 2026-11-12:
"chat attachments in PR Watch app don't work correctly, by default pasted text should be an attachment, also a
clipboard image should be able to be pasted and preview as an attachment before sending"; of the three breaks: "all
of it"; of the large view: "opened preview should be a fullscreen popup"; of the answer boxes:
"chat-attachments-4 - yes".
Then (2026-11-12 12:25) a chat's session is no longer held to a list. It may run any command and any tool that your
own settings allow. The app's tools for a chat stay, as advice in its context. The thread still draws only the kinds
it knows, which are `say`, `ask`, `changed`, `working` and the spec's own. A chat's session starts with your first
message, not on open. The New ticket chat still starts with its opening press, which asks for a draft. Two older
Thens read on as they are. A message sent while a question is open keeps its texts and files, since the box no
longer answers a question. By itself a chat rewrites no question for others, and that is now advice. Was: "it may
run no other word of the command", and a session started on open. Why: the maintainer, 2026-11-12 11:24: "it is not
guarded or filtered in any way, just like we do here" ("A chat has its own session", its Then of the same time).
Then (2026-11-14): every chat's first message says again that you read only the chat, and that text in the session's
window is not seen. A chat's turn that ends while your message is the thread's last is sent back once, and the
session is told to answer with `prw chat <id> say`. Any message of the session after yours counts as an answer,
including `changed` and a draft. The app never copies the window's text into the thread. Why: a New ticket chat
answered in its window at 03:41 and the panel showed nothing. The old app had these words and the Rust port dropped
them. The dev chat took the Recommended pick of [chat-reply-missing-1] at 03:57 in night mode, and you did not
answer it.
Then (2026-11-22) there is one chat dock, on the right of the window by default, with one tab per chat. A chat differs only by its first context. That is a PR, a ticket, a question or nothing. The first context is everything the app knows of it now, its metadata and its status. A use gives no words, cards, ending or guard of its own. Clear starts a clean chat with only the app's basic context. "+" opens another clean tab. Was: a spec per use, each with its own tools, view and ending, and a guard on the chat's session. Why: the maintainer, 2026-11-22 02:29, "the only thing that differentiates chats is the initial context" and "it's the same chat as this chat we have, no limitations or guards". At 02:33: "starts with - meaning has all the current metadata/status info about the PR or Ticket". At 03:03: "the chat is the apps interface with the user, not the PR's interface, not the ticket's interface". Topic `dev/topics/chat-dock.md`.
Then (2026-11-22) a chat widget is a reusable piece the session puts in the thread by name. Examples are a draft row, a set of buttons and a dialog. The widgets are one catalogue, shown in the UI kit pane. Each has one button that closes it, "Chat about this" or "Dismiss", and you go on in the chat. Nothing is put in the box, because the session knows which widget it opened. You can ask for a widget in words. What a widget does you can also do by typing, except Create it and Update, which only your press makes (the 2026-10-21 press rule). The app adds no ask of its own, so a merge, a forced push and a change on another card have no widget. A question is plain text and no widget. The answer boxes of the 2026-11-12 Then are gone, since a question is answered in the chat. A message with files is how you hand the session a file. The Chat button on a question row and its `--replaces` of the 2026-11-11 Then are not built, because the row's press is the chat. Why: the maintainer, 2026-11-22 02:50, "all the QoL features in chat, like buttons and dialogs" are widgets that "can be achieved just the same by interacting with the chat directly". At 02:58: "not a widget, a question is text, we don't need to overengineer questions".
Then (2026-11-22) the chat widgets speak A2UI (https://a2ui.org, github.com/a2ui-project/a2ui, Apache-2.0), an open protocol for an agent that answers with widgets from a catalogue. We implement it in Rust with our own egui renderer. We write no widget protocol of our own. The catalogue is an A2UI catalogue file. The session sends `updateComponents` and `updateDataModel`, and an act press goes back as `action`. "Chat about this" and "Dismiss" still put nothing in the box. Why: the maintainer, 2026-11-22, of A2UI: "seems like something we're doing with chat-widgets", then "it's just a specification/protocol it's not an implementation". A tested protocol comes before one of our own.
Then (2026-11-25) Chat is a small icon on every repo, PR, ticket and subtask row, at rest, not a text button on an opened card. In the Detail panel it is icon and text, beside Stages and Expand. Its press opens a chat with that thing as the first context, and nothing else differs. Was: Chat on an opened card only. Why: the maintainer, 2026-11-25, "chat should be an icon on everything, a repo, a ticket, a subtask, it just adds initial context". Built by part 8 of the one-chat item.
Then (2026-12-02) the devboard's dock offers its own five questions, not the app's. They are Status, What waits for me, What is stuck, What shipped and Usage. They were picked from what the maintainer asked most in a month of dev chat. The host hands its chip list to the chat view, so the app keeps its five and a card its one. Why: the app's five are about PRs and Jira, and the dock has no PR and no ticket. The maintainer said yes to [devboard-chips-2].
Then (2026-12-04) a chat's chips come from its own session, not from fixed lists. A chat that opens with no talk asks its session for three to five chips. The session sends them as an A2UI widget. It picks them from where the chat is opened, such as a ticket, a PR, the whole app or the devboard. A press sends the chip's question as a normal message. That turn runs on the smallest model. The fixed lists of 2026-12-02 and the app's five and one go. Why: only the session knows the ticket's or PR's real state, so its chips fit. The maintainer said yes to [chat-chips-1].
Then (2026-12-07) a question with a few fixed answers may show them as buttons. The session posts them as an A2UI widget. This lifts "A question is plain text and no widget" for such questions. A skill teaches the chat sessions when a widget beats a text message, and it holds ready widget lines. A press sends the answer, and you can still type. Was: a question was plain text only. Why: in six days with widgets no session posted one, and the maintainer picked the skill on 2026-12-07, in [a2ui-use-1].
