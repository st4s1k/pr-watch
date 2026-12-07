---
name: a-chat-has-its-own-session-it-reads-its-cards
date: 2026-10-20
section: how-we-build
state: in force
---

# A chat has its own session; it reads and messages any session only through PR Watch; a told session may ask back. The session is your own Claude with no guard, it steers the flow as you, and the app asks nothing for it (2026-10-27, ask back 2026-11-09, no guard 2026-11-12, any session 2026-11-22).

Every chat starts a session of its own; the Ticket chat no longer borrows the ticket's. A chat talks only to PR
Watch's own sessions of its card. It reads the history of each, live or ended, read-only (`sessions <id> read`). It
messages the story's sessions while they run (`sessions <id> tell`). A running fix session hears only about its own
findings and comments, never a new change. Never a private review, your own sessions or another card's. A change asked
in the chat is the event "change asked", sent through the door (`bin/core/statemachine.py`, `bin/tickets/states.py`),
sender "you via chat". The case "the open PR needs a change" moves to Reworking. The app, never the chat, resumes the
build session (the one conversation with the plan), the merge held while it is open. The case "the plan changes" goes
back to Planning; an answer only moves nothing. A question to an ended session is answered from its history. Rework is
the build session's job, never the fix session's. These wait for state machine step 3. PR Watch sends each message
with its messenger, in the receiving session's own mode, marked, once. A session mid-turn gets it when its turn ends.
One held by a prompt gets nothing. A gone one gets nothing, and the chat says "Resume it on My tickets". The chat
never uses SendMessage and never waits inside a turn. The told session replies with `chat <id> say` while its ask is
open, shown under its name. While the story's session has a question open, what you type is its answer, word for word,
as today. A chat never starts, stops or resumes another session, pushes, writes outside its folder, writes Jira or
changes another session's work. Each spec lists its words once (`Word(name, forms, says)`). The permission list, the
guard's words and the first message come from it. `tests/test_chatwords.py` runs every word of every spec through the
list and the guard, bare and with arguments. A chat's session runs on a new "Chat" row of Settings › Model, Claude
Code's own by default. Spec: `dev/specs/chat-sessions.md`. Why: the maintainer, 2026-10-27: "didn't we agree somewhere
that a chat session is a new session? it can interact with card related sessions, albeit PR or ticket, messaging them,
reading their histories if they are ended, to avoid interfering with the actual session work (like fix, or other
specialized session)"; then "own session but we need to determine a robust set of permissions and communication rules
to avoid bugs, like not having a permission for something and stuff". To the spec's four questions, all as proposed. A
new "Chat" model row. The story's and fix sessions (a fix session only about its PR's work). What you type is the
answer, word for word. Live and ended history, read-only. Then, on a change asked of an ended session, the maintainer
picked "through the table" (2026-10-27). Fix sessions keep only findings and comments, and the move goes through the
table's door (`dev/specs/state-machine.md`, "Chat with the ticket session"). Then the Ticket chat gets `ticket-draft`,
as New ticket has, limited to editing its own ticket and its subtasks. Only your "Update <KEY>" press writes Jira (the
2026-10-21 press rule stays). The preview shows an edit's body as a diff, variant A (the maintainer picked "A, lines
in place", 2026-10-27, ~/.pr-watch-dev/mockups/ticket-edit-diff/). It has a count line, changed lines red and green with the
changed words marked, unchanged runs folded.
Then (2026-10-27): "These wait for state machine step 3" now means step 5 for "change asked" and Reworking; the
session words they named shipped on 2026-10-20. The maintainer: "step 5, as the spec says".
Then (2026-10-31, `prw`): a chat's thread is in pr-watch.db (`chats`, `chat_messages`, `chat_asks`) and its session's
folder is `chats/<id>/`. A chat idle for 30 minutes ends its session. The New ticket chat ends with it; the Ticket
chat stays and your next message starts the session again. `tell` answers "Queued for <name>" and sends once, marked,
when the session is idle. A working one gets it after its turn, and one held by a prompt gets nothing. After 10
minutes without a reply, the chat says "<name> has not answered yet". The story's `ticket-needed-done <id>` takes its
own ask back; another story's is refused. A change asked through the door waits for rust-pr-flow.
Then (2026-11-09 14:04) each My PRs card and each opened My tickets row has a chat of its own, with your authority. It
unblocks its card and tells you the state of the card's sessions. Its head lists those sessions with their live state,
your own session first. A switch that can be flipped back flips at once, with Undo in the thread. A rebase, a push, or
a session start or stop is a step you press first. It shows the same rows as the card's dialog, plus Scope and Undo.
The chat may message your own session, and each message shows in the thread. While your session holds the ticket, a
pressed rebase runs as Rebase now does. The chat then tells your session to pull before its next push. It may edit PR
Watch's own comment on its PR, keeping the old body for Undo, never anyone else's. It never merges without approval,
never force pushes over the lease, and never acts on another card. Each action is an Activity line, "you via chat".
Chat shows only on an opened My tickets row. For card chats, the sentences above no longer hold where they keep a chat
from starting or stopping sessions, pushing, or messaging yours. Why: the maintainer, 13:09: "I wanted a chat
interface for the user to be able to chat with each PR or ticket, and perform actions via chat, to unblock stuff like
we are unblocking now". Then on mockup ~/.pr-watch-dev/mockups/card-chat/: "One chat per card", "Switches at once, rest waits",
"Yes, shown in the thread", "Rebase, then tell your session", "Only on the opened row" and "Yes, with Undo" (topic
card-chat).
Then (2026-11-09 16:35) the maintainer picked "Only after the pass (Recommended)". The card chat may not edit a review
lock comment while its pass runs, because the pass rewrites that comment each minute. After the pass it may, with
Undo. This narrows the 14:04 line on editing PR Watch's own comment.
Then (2026-11-09 18:06) a told session may also ask you back with `chat <id> ask` while its ask is open. The question
shows in the thread under its name and keeps the ask open. Your answer goes to that session, as `tell` sends it. Its
`say` gives the result and closes the ask. A refused word states the real rule, and the chat words its asks for that
reply. Was: the told session replies only with `chat <id> say`. Why: at 18:05 the maintainer said "yes yes yes" to the
true refusal words, a question back, and an ask kept open for it (topic chat-wrong-session).
Then (2026-11-12 12:25) a chat's session is your own Claude session, with its card's context and no guard. It starts
as Start in my session does, with your settings and permissions. It has no guard hook, no permission mode and no word
list. On top of your settings the launch allows only PR Watch's own command. Its first prompt is the card's context,
and the `prw` words in it are advice. Its name follows the one name rule, with its stage last. A Ticket chat is
`<ticket>-<repo>-ticket-chat` and a PR chat is `<ticket>-<repo>-<number>-pr-chat`. The New ticket chat stays
`<id>-chat`, and Ask PR Watch is `app-chat`. Opening a chat starts nothing, and your first message starts its session.
"End chat session" showed only while that session ran (the button went on 2026-12-07). The bottom box speaks only to the chat's session, and its
placeholder names it. It never answers a work session's question. Such a question is a bubble with its asker's name
and its own answer row, the same part as the card's. The recommended answer is a button, and a field takes another
answer. An amber line over the box shows while an open question is out of view. A told session that asked back is
answered on its bubble too. Three hard actions are never refused and never silent. They are a merge, a forced push
that names no lease, and a change on another card. A hook answers "ask", a second hook writes a bubble with buttons in
the chat, and your press lets the session go on. Every other prompt of the chat's session shows the same way. Work
sessions (plan, build, fix, review, conflict, check, watch) keep their guard.
Was: a chat's session ran under the guard on a fixed word list. What you typed was the answer to an open question. A
chat never started or stopped a session, pushed, wrote Jira or changed another session's work. A card chat was refused
a merge without approval, a force push over the lease and an act on another card (14:04). Those three now ask first. A
card chat was refused an edit of a review lock comment while its pass ran (16:35). It now asks first and says the pass
will overwrite the edit within a minute. Why: on 2026-11-12 a Ticket chat could not open a draft for its user, and their
order went to a plan session as its answer. The maintainer, 11:24: "I don't like when a chat can't do what I tell it
to do, and it should be generalized, when I open a chat for a PR or ticket, it only adds relevant context, but it is
not guarded or filtered in any way, just like we do here". At 11:43: "I thought we would have a dedicated chat
session", then "regular claude session ...-pr-chat" and "regular claude session ...-ticket-chat". At 11:45: "a guard
only if it prompts a decision in chat with buttons and stuff, never block the user from something, it's bad". At
12:25: "your picks", on the mockup (`~/.pr-watch-dev/mockups/chat-unguarded/sheet.png`) and on the first message starting the
session. Topic: `dev/topics/chat-unguarded.md`. Items chat-own-session, chat-answer-row and chat-hard-asks.
Then (2026-11-12 12:46) a chat steers its card's flow as you. It does what the card's buttons do. It starts, tells,
stops and resumes a session, flips Auto-fix and Auto-push, starts a review, and moves the PR or the ticket to another
stage. Each is a `prw` word it runs as you. A stage move goes through the door, so the state machine stays the one
writer. Every move a card's button makes gets such a word, and a test holds that. Only the three hard actions ask
first. A switch it flipped has Undo in the thread, and each act is an Activity line, "you via chat". A stop from the
chat holds the work at its stage, and nothing starts again by itself. Stop and Resume themselves are settled in the
topic session-no-end. Was: a rebase, a push, or a session start or stop was a step you pressed first (14:04). Why: the
maintainer, 12:46: "also, I want to be able to manipulate the flow from chat to make course corrections if needed".
Item card-chat-steps.
Then (2026-11-14) a chat's first prompt holds the thread so far. A message that starts a session is in it and is not
typed again. Was: the Rust port dropped the thread, so the message that started a Ticket chat's session never reached
it. The old app kept it (`bin/chat/session.py`, `SO_FAR`). Item port-chat-losses.
Confirmed: "dev chat, 2026-11-14 04:03, night mode, Recommended pick of [jira-assignee-name-2]".
Then (2026-11-14) the family refusal of `prw ticket-draft` goes with the word list, and the chat may draft a new
subtask under its own ticket. A change on any other card asks with buttons and runs on your press, by the hard-asks
rule above, and is never refused. Two words are added, `prw jira parent <KEY> <PARENT>` and `prw jira assign <KEY>
<name|me>`, as the 2026-11-12 12:46 Then says every move gets a word. Was: the Ticket chat's `ticket-draft` took only
`edit`, `body` and `set summary=`. It worked on its own ticket and its subtasks. No word moved a ticket under a
parent. Why: on 2026-11-14 at 03:57 and 04:04 a Ticket chat refused to move a ticket or draft a new subtask. The
maintainer moved it by hand. Items chat-own-session and jira-parent-assign.
Confirmed: "dev chat, 2026-11-14 04:03, night mode, Recommended pick of [jira-assignee-name-3]".
Then (2026-11-22) a chat's first context is everything the app knows of its PR or ticket now. A chat reads and messages any session, not only its card's. The two rules for the one who receives stay. A private review is never messaged, and a fix session hears only about its own findings. The app makes no ask in a chat. It asks nothing before a merge, a forced push or a change on another card. The hook and the bubble of the 2026-11-12 Then are not built. A work session's question is plain text in the chat, so the answer row and the amber line of that Then are not built either. The session asks by its own judgment, as Claude does. Was: a chat read and messaged only the sessions of its card, and those three actions asked first. A chat has no card of its own now, so each such ask would fire all the time. Why: the maintainer, 2026-11-22 03:03, "there's no other card for a chat, chat operates at the whole application level" and "they have the responsibility and agency to do so".
Then (2026-11-22) a chat's session runs with no permission prompts at all. Its launch sets the permission mode that never stops on a prompt, so the session never waits for a press that nobody sees. Was: the launch gave a chat no permission mode, and your settings decided what it was asked. Why: the maintainer, 2026-11-22, "yes to all your picks", on the pick that chat sessions run with no permission prompts at all (topic chat-dock, [chat-dock-5]).
