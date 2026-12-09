# Chat sessions: who they talk to

Settled 2026-10-27 (section 7); queued as section 6's items. Sections 2 and 4, a chat's word table and its never list,
and checks 1 to 5 and 7 of section 5 went with the guard of a chat (2026-11-22). The goal: a chat never breaks for a
missing permission, and never gets in the way of a session at work. The maintainer: "it can interact with card related sessions, albeit
PR or ticket, messaging them, reading their histories if they are ended, to avoid interfering with the actual session
work"; then "own session but we need to determine a robust set of permissions and communication rules".

## 1. Who

A chat's session is your own Claude session: no guard, no word list and no permission prompts (DECISIONS, "A chat has
its own session", 2026-11-12 and 2026-11-22). It starts on your first message, in the folder of the chat's first
context: the ticket's folder, your folder of the PR's repo, or the chat's own folder. Its first message holds the
card's whole text and the time it was read: the Jira ticket, each PR as GitHub has it, PR Watch's view of the card,
why its review waits (the Review queue's words, `/api/queue`) and the card's sessions with their state, as facts and
never a diff or a comment's text (`prw read card <KEY|repo#n>` gives the same text fresh). It is named as every session
is, with its stage last: `<ticket>-<repo>-ticket-chat`, `<ticket>-<repo>-<number>-pr-chat`, `<id>-<repo>-chat` or
`<id>-chat`. A chat opened on a repo has the args `{"repo": <name>}` and starts in your folder of that repo, or in its
own folder when you have none. The name is
only a name: Start, a claim, Auto-fix and the owner's clock never count a chat as a session on the card. A chat that
stopped takes up its own ended session, by its id, so a chat from before these names goes on under its old name; a new
session is named by its job. A new chat on the card never takes up an earlier chat's. The app's own first words (a
ticket is needed) are kept with the chat and heard at every start. Its launch sets
`skipDangerousModePermissionPrompt`, so Claude Code's accept dialog of the no-prompt mode waits for nobody in the
hidden terminal. A chat that started before the guard went has the guard's hook still: `prw guard` lets a `chat` call
pass.

A chat talks to any session, your own included: one of its card by its role, any other by its id. Two rules protect the
one who receives, whoever sends: it never messages a private review, which holds a lock on GitHub, and a running fix
session hears only about its own findings and comments, never a new change (Q2).

Only a plan, build or chat session can answer. Any other, your own included, gets the text with no reply request,
and no ask stays open. Your own session has no hooks, so it gets the text at once.

The roles are `story`, `story@<repo>`, `fix#<PR>`, `review#<PR>` and `yours`. A Resume gives a new id, and the role
follows it.

An end that cuts your open order (your message last, or the session's working line with no answer) starts the
session again once with the thread, and its line names the end's reason (`ended_why` on the session's row). A second
cut of the same message starts nothing: its line names both reasons and that your next message starts it again.

The window shows the chats as tabs of the Chat panel (`ChatTabs` in prw-window). A tab's × hides it and posts nothing,
**+** opens a clean chat, and **Clear** (`POST /api/chat/clear`, `Api::clear`) ends the tab's session and opens a clean
chat under the same tab. The read of a chat gives `waits`, `unread` and `session`, the name its session has or will have
(`ChatSession::name`, through `Job::name`). A chat on a card also gets `sessions`, the head of the card's sessions
(`Members::heads`): each one's name, role, whether it is yours, `live`, `busy` and `updated` from Claude's own session
list (`Listed`), its state, since when and its branch, never its text. The card text's Sessions part ends with your
session that holds the ticket from outside PR Watch, when there is one (`Owner::holder`). A chat opened by a question has the args
`{"key": <KEY>, "question": <id>}`. Its session is its own, `<id>-<repo>-chat` in the ticket's folder, never the
ticket's chat's session. Its first message holds the question's parts (`Others::question_text`) before the
card's text, and its read says `waits` while the question has no answer; a ticket's chat says `waits` while the
ticket's session asks. The chat's session answers with `prw press question <KEY> <id> "<answer>" [<link>]`. The box speaks only to the chat's own session: a work session's open
question is answered in words, never by the box itself.

## 3. Messaging

1. Read first. The chat answers "how is it going?" from `sessions list` (state, its line, since when) and
   `sessions read`. `prw read session <id> [--last n]` reads any session, live or ended, not only the card's, and
   `prw read card <KEY|repo#n>` gives the card's whole text fresh.
   It sends a message only to ask a session to do or decide something the log cannot answer.
2. Only through `sessions <id> tell`. PR Watch sends it with its messenger, in the receiving session's own mode, with
   a mark (the chat id and the ask number). Never SendMessage: Claude Code holds a message between sessions in
   different modes, and a chat runs in don't-ask while a ticket's session runs in auto.
3. The word answers at once ("Queued for PRJ-1 · Implementing") and hands the message to PR Watch's server. The chat's
   session then ends its turn. It never waits inside a turn.
4. Busy: a session mid-turn gets the message when its turn ends. Its Stop hook tells PR Watch, and each check looks
   too. An idle session with background runs gets it now. A session held by a prompt in its window gets nothing, and
   the thread says "PRJ-1 · Implementing waits for your approval in its window", with Open terminal.
5. Once: one open ask per session per chat. A second tell before the first went joins it. Before each send, PR Watch
   looks for the mark in the session's log. A send that timed out is "maybe sent": PR Watch looks for its mark, and
   never sends it again blind.
6. Gone or ended: a question only is answered from the history, and nothing is sent. A change asked goes through
   the door as rule 10 says. A fix session that ended is only read.
7. Replies: the told session replies with `chat <id> ask "<question>"` for a question and `chat <id> say "<result>"`
   for the result. PR Watch takes either only while that session holds an open ask from this chat. An `ask` keeps the
   ask open: your next answer goes to that session, as `tell` sends. A `say` closes the ask. Both show in the thread
   under the session's name. The chat's session does not repeat them: it gets the replies with your next message
   ("Since your last message: …"). Any other word is refused: "a told session may only ask or say while its ask is open".
8. No reply 10 minutes after the send: one line, "PRJ-1 · Implementing has not answered yet".
9. The card's open question: what you type goes to the chat's own session, never to the story's session. You decide
   in words, and the chat's session passes the answer on. The session's ask, plan, PR and ticket-needed still show in
   the thread, as now.
10. A change asked goes through the table (`dev/specs/state-machine.md`, "Chat with the ticket session"). The chat's
   session sends the event "change asked" through the door (`bin/core/statemachine.py`, `bin/tickets/states.py`),
   sender "you via chat". "The open PR needs a change" moves the story to Reworking. The app, never the chat, then
   resumes the build session, the one conversation with the plan. The merge holds while the change is
   open. "The plan changes": back to Planning. An answer only moves nothing. Rework is the build session's job, never
   the fix session's.
11. A card's buttons are words of `prw press <button> ...`, each run as you. `Steer` (`crates/core/src/action/steer.rs`)
   gives each one's call and what it does, once, and lists the buttons a card has no word for with the reason. The chat's
   first message and `prw press` alone print the same lines. The press is the page's own (`CardButtons` in prw-serve).
12. A My tickets row's presses are words of `prw press <word> <KEY> ...`, each run as you. `TicketButton`
    (`crates/core/src/action/ticketbutton.rs`) holds each press once. `Steer::ticket` gives its call, or the reason
    it has no word. The press is the page's own (`Press` in prw-tickets). The test
    `every_ticket_post_is_a_press_or_says_why_not` holds each POST under `/api/tickets/`.
13. A word run by a chat's session counts as you. Activity says "you via chat" (`Caller` in prw-core). A card switch
    it flips adds a `switched` line to the thread, drawn as a `changed` one but never taken for a draft's change.
    Its Undo is the opposite press (`ChatUndo` in prw-serve). A press that changes nothing, or that is refused, adds
    none. `prw switch <repo#n> auto_fix|auto_push` on a PR with a card of yours is that same press. With no card it
    only keeps the switch.
14. `prw pr-edit` from a chat edits any watched PR's title, description, base and reviewers at once. `prw pr-comment`
    edits a comment or review body that is yours and carries PR Watch's footer (`CommentEdit` in prw-reviews). Each change is a
    `Changed` (prw-core): an `edited` line in the thread and an Activity line "you via chat". A base, a reviewer
    change and a comment edit have an Undo. A title and a description have none. Each comment edit keeps its own old
    body before the write, until its Undo or the PR closes. A line's Undo writes only while the comment still says what
    that edit wrote. An inline comment is left out.
    A work session still edits its own PR only, and never its reviewers.
15. `prw jira parent <KEY> <PARENT>` moves a ticket under a parent, and `prw jira assign <KEY> <name|me|account id>`
    assigns it. A name must match one person in Jira exactly (`Match::account` in prw-jira, the draft's own lookup).
    Nobody or several people are refused, and nothing is sent. Both run as you, with no ask.
16. `prw question <KEY> ... --note` keeps a note: it blocks nothing, and the ticket never waits for a decision on it.
17. A chat's session keeps a widget in the thread with `prw chat <id> widget '<one A2UI message>'`, or with
    `widget --file <file>`, one message per line. The messages are A2UI v1.0 (`crates/features/chat/a2ui/SOURCE.md`).
    `widget --catalog` prints the catalog. `Check` (prw-chat) checks each line against A2UI's schemas and the catalog.
    A wrong line keeps nothing and answers A2UI's `error`, with the path of the wrong part.
    A `createSurface` is one `surface` message. A later line for its `surfaceId` joins that message, so the widget
    changes in place. `deleteSurface` closes it, and the id is free again.
    A press posts `/api/chat/widget`. It adds an `action` message, your bubble with the button's label, and types one
    A2UI `action` line into the session. The message keeps that line in `fields.a2ui`, since the window reads
    `fields.action` as text. A second press of the same button sends nothing. A button of a list's row is kept
    with its row (`key`, `pick@/items/1`), so each row is pressed on its own.
    `/api/chat/widget/close` closes a widget and sends nothing.
    Left out of A2UI: the A2A extension, the capabilities messages, function calls both ways and `sendDataModel`.
    The values a session needs come in the action's `context`.
    The toolkit draws a widget (`SurfaceView` in prw-ui), and the UI kit pane shows five in their five states.
    The ticket draft's row is the fifth: `DraftRow` in prw-ui, one part above the box, never a surface.
    `prw ticket-draft <id> create [anyway]` and `update` make the calls of Create it, Create anyway and Update, so a
    typed "create it" writes Jira as the press does. A draft that is gone answers its read with `written`, the
    newest ticket made, so the row says "<KEY> created" after a typed create too.
    The first prompt's widget advice has a second example, a Jira comment with Post it. The session posts it with
    `prw jira comment <key> <file>` on that action, once.
    The window draws each open widget in the thread (`ChatSurface` in prw-window) and resolves its bindings, templates
    and checks with `Dynamic` (prw-core). Text typed in a widget stays across a read. A press posts the event with its
    `context` resolved; an `openUrl` press opens the address and sends nothing.
    The catalog is A2UI's basic catalog cut by `Drawn` (prw-core): 13 components and 12 functions, with our
    `a2ui/instructions.md`. `a2ui/SOURCE.md` lists what is left out, with why. The first prompt names the word and
    `widget --catalog`.
18. The box takes text over 200 characters as a row, and shorter text as typed. A pasted picture becomes the row
    "pasted picture.png", a PNG with a thumbnail. A file copied in Finder (`arboard`'s file list) and a dropped file
    attach as a picked one. "Picture or file…" opens the system's file dialog (`rfd`, `SystemDesk` behind `Desk`).
    A sent picture is drawn from its kept path, read by egui's own loaders. A click on a thumbnail shows the picture
    large (`PictureDialog`), until Esc, a click outside or its cross.

## 5. The check that stops "missing permission" bugs

The reply command a chat tells a session (`chat <id> ask` and `say`) passes that session's list and guard. That covers
the fix session's (`bin/fixtools.py`) and the ticket's session's (`bin/devhands.py`). A chat's own words need no check:
its session has no list and no guard.

## 6. Items, each test first and seen failing

1. **A start record says "started" while no process runs, so Resume refuses.** *(S · bug)* Why: the tickets' sweep
   (`bin/tickets/start.py` `sweep`) ends a "started" record only when tmux says its pane is dead or its window gone.
   It has three holes. A failed tmux read counts as running (`core/tmux.py` `dead`). A Claude stuck exiting (ps state
   E or Z) keeps the pane up. A window that went keeps its record until the next check. Start then says "PR Watch's
   session is on PRJ-1 already". Fix: the sweep and Resume use DECISIONS' live rule (one ps call: it runs, its start matches, it
   is not exiting). A "started" record over 2 minutes old with no live process ends ("no process ran"), and Resume
   goes on. Reuse `settle` from 04297ec. Test in `bin/tickets/tests/`: pane up, no live process, Resume starts it.
2. **One table of words per chat.** *(M · bug)* `Word(name, forms, says)` in `bin/chat/spec.py`; `rules_of`, the
   guard's limits and the "Your words" block all come from it. New ticket's context loses its word list. Test: checks
   1 to 5 and 7 of section 5.
3. **The `sessions` word: list and read.** *(M · behaviour)* `list`: each session of the card, its role, name, state
   (working, idle, waits for approval, ended and how), its line and since when. `read <who> [--last <n>]`: its last 40
   prompts and answers from its Claude Code log, live or ended. It prints plain text, no tool output, 800 characters
   each, through the spec's `clean`. Only the chat's own session runs it. Tests in `bin/chat/tests/test_sessions.py`: another
   card's session is refused; an ended session's history reads.
4. **`sessions tell`, the reply, and a change asked through the door.** *(M · behaviour)* Waits: state machine step 3.
   Rules 3.2 to 3.8 and 3.10: one marked send, the reply with `chat <id> ask` or `say` under the session's name, the event
   "change asked" with sender "you via chat". A fix session hears only about its own findings and comments.
5. **The Ticket chat gets its own session.** *(M · behaviour)* Waits: state machine step 3. Remove `Spec.borrow`,
   `Borrow` and `told()`. The Ticket spec launches like New ticket's: its own context, no pr-implement, the "Chat"
   row, the idle end, End chat session, × hides. The card's answer stays a spec hook run first (rule 3.9). It gets
   `ticket-draft`, and drafts any ticket you ask it for (2026-11-19). Your press of
   "Update <KEY>" writes Jira, and so does a typed "update it" (DECISIONS 2026-10-21, Then 2026-11-22). The preview's highlight of body changes is not in this item.
   Waits: the ticket-edit-diff mockup.

Order: 1, 2 and 3 now, as they change no state. 4 and 5 wait for state machine step 3; 5 needs 4.

## 7. Settled by the maintainer, 2026-10-27 (all four as proposed)

- **Q1. Model:** a new row, "Chat", in Settings › Model, Claude Code's own by default, for every chat's session.
- **Q2. Who a chat messages:** the story's sessions. A fix session keeps only its findings and comments. A chat
  reads it, and tells a running one only about those, never a new change. Then (the
  maintainer, "through the table"): a change asked is an event through the door; the app resumes the build session.
- **Q3. A question open on the card:** what you type is the answer, sent word for word by PR Watch, as today.
- **Q4. History:** a chat reads the history of live and ended sessions alike, read-only.

## Decisions this changes

- "My PRs groups PRs by ticket", part 2 (2026-10-21): the Ticket chat has its own session, no borrow. Kept: it never
  starts or closes the ticket's session, and your answer goes as the card's.
- "A chat's session reads with PR Watch's own words" (2026-10-26): the Ticket chat has its own table now.
- "PR Watch's own sessions may always run its own command": the own fixer's words gain `chat`, only to answer a chat
  that asked it.
- "You talk to a part of the app through its chat": another session may now post `say` in a chat, only while it
  holds an open ask from that chat.
