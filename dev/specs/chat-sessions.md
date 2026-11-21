# Chat sessions: who they talk to and what they may run

Settled 2026-10-27 (section 7); queued as section 6's items. The goal: a chat never breaks for a missing permission,
and never gets in the way of a session at work. The maintainer: "it can interact with card related sessions, albeit
PR or ticket, messaging them, reading their histories if they are ended, to avoid interfering with the actual session
work"; then "own session but we need to determine a robust set of permissions and communication rules".

## 1. Who

Every chat has its own session; the Ticket chat stops borrowing the ticket's. A chat talks only to PR Watch's own
sessions of its card: never to your own sessions, another card's sessions, or pr-watch-dev.

| Chat | Where | Its card's sessions |
|---|---|---|
| New ticket | My tickets | the session that said a ticket is needed |
| Ticket | My PRs, one per story | the story's session (`<KEY> · Implementing`), its other-repo sessions, each PR's fix session (`<KEY> · Fixing #<PR>`), each PR's private review |
| PR card (later) | a My PRs card | that PR's fix session and private review, its story's session |
| Settings, Questions for others (later) | their page | none |

A chat reads the history of each of them, live or ended (Q4). It messages the story's sessions while they run. A
running fix session hears only about its own findings and comments, never a new change (Q2). It never messages a private review, which holds a lock on
GitHub. Nor the session that asked for a ticket, or one that ended.

A chat names a session by its role, not its id: `story`, `story@<repo>`, `fix#<PR>`, `review#<PR>`. A Resume gives a
new id, and the role follows it.

## 2. Permissions: one table per chat

Today the context text names commands by hand, apart from `ctl_words`. The bare-word bug lived in that gap: the
guard checks only the word, the list wants `<word> *`, and a text said `board [open]`.

The fix: each spec lists its words once, as `Word(name, forms, says)`. A form is one sample argument, and `""` means
the word runs bare. Code makes three things from that one table:
1. the permission list: `Bash(<ctl> <word> *)`, plus `Bash(<ctl> <word>)` when a form is bare;
2. the guard's `ctl_words`: the names;
3. the "Your words" block of the session's first message, from the forms and says. A context never names a command.

| Chat | Words |
|---|---|
| every chat | `chat <id> <kind> "<text>"` (its own thread), `sessions <id> list`, `sessions <id> read <who>`, `sessions <id> tell <who> "<text>"` |
| New ticket | and `ticket-draft`, `code`, `board`, `prs`, `pr-checks`, `refs` |
| Ticket | and `ticket-draft` (only `edit` of its own ticket and its subtasks), `jira transition`, `line`, `row`, `qa` on its own ticket (only on your ask), `code`, `board`, `prs`, `pr-checks`, `refs` |

Tools: `Read`, the spec's skill and `writing-std`. Nothing else: no free Bash, Grep, Glob, Edit, Write, Agent, Monitor
or SendMessage. The guard keeps writes in the chat's folder and the temp folders, and refuses every Jira write but those four on the Ticket chat's own ticket.

The "Your words" block ends with one rule: one plain command per call, with no pipe, `&&` or `$(…)`. Each word cuts
its own output, so the session never needs `| head`. The Ticket chat follows no build skill: its rules sit in its
context.

## 3. Messaging

1. Read first. The chat answers "how is it going?" from `sessions list` (state, its line, since when) and
   `sessions read`. It sends a message only to ask a session to do or decide something the log cannot answer.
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
9. The card's open question: while the story's session waits on a question, what you type is its answer. PR Watch
   sends it word for word, as My tickets' card does, with one mark whichever page you typed on (Q3). The session's
   ask, plan, PR and ticket-needed still show in the thread, as now.
10. A change asked goes through the table (`dev/specs/state-machine.md`, "Chat with the ticket session"). The chat's
   session sends the event "change asked" through the door (`bin/core/statemachine.py`, `bin/tickets/states.py`),
   sender "you via chat". "The open PR needs a change" moves the story to Reworking. The app, never the chat, then
   resumes the build session, the one conversation with the plan. The merge holds while the change is
   open. "The plan changes": back to Planning. An answer only moves nothing. Rework is the build session's job, never
   the fix session's.

## 4. Never

A chat's session never:
- starts, stops, resumes or ends any session but its own: only the table's move makes the app resume one;
- pushes, commits or merges, or writes a file outside its chat folder;
- writes to Jira: no create, edit, comment or move (a draft waits for your Update press);
- changes another session's work: no `change`, `step`, `ask`, `claim`, `wait` or `reply`, so it asks the owner;
- messages a review, your own sessions, or another card's sessions.

No chat's table has a word for these, so the permission list and the guard both refuse them.

## 5. The check that stops "missing permission" bugs

One test file, `tests/test_chatwords.py`, runs over every spec in `bin/chatuses.py`. It needs no tmux and no Claude
Code: it reads rules the way Claude Code does (`tests/permrules.py`).
1. Each form of each word passes the permission list and the guard, the path in both quotings. A bare form passes bare.
2. Every `<ctl> <word>` the first message names is in the spec's table, and every word of the table is named there.
3. `pr-watch-ctl.sh` sends every word of every table to a script.
4. A chat's guard words are never empty, because empty means every word.
5. The guard holds no chat word that no table gives.
6. The other side: the reply command a chat tells a session (`chat <id> ask` and `say`) passes that session's list and guard.
   That covers the fix session's (`bin/fixtools.py`) and the ticket's session's (`bin/devhands.py`).
7. Every skill the first message names is on the list.

A new chat spec is covered the day it joins `USES`.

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
   `ticket-draft`, limited to `edit` of its own ticket and its subtasks; another key is refused. Only your press of
   "Update <KEY>" writes Jira (DECISIONS 2026-10-21). The preview's highlight of body changes is not in this item.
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
