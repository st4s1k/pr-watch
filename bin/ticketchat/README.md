# ticketchat

A ticket has a chat (a Chat button in its card's bar) with the ticket's own PR Watch session. The chat is the chat part (`bin/chat/`) with
this feature's spec; it has no session of its own: it borrows the ticket's (`Spec.borrow`), so opening it starts nothing
and nothing in it ends the session. The page side is `dashboard/ui/ticketchat/`.

What you type goes to the ticket's session in the chat's words (it answers with `pr-watch-ctl.sh chat <id> say`). While the
session has a question open, what you type is its answer: it goes as My tickets' card sends it (`tickets.send_answer`), so
one answer has one mark, whichever page it was typed on. The session's `ask`, `step planned`, `step pr` and `ticket-needed`
commands show in the chat too, as a question, a plan card (Build it), a card for the PR and a card (Open a ticket…, Chat about it, Not
needed); `unask` and the build's start show as lines.

## What it takes

- From the host (`core/host.py`): `config()`, `clock()`, `report(...)` for a message it could not show.
- From the health part (`health.api`): `live(record)`, for a chat's "on".
- From the chat part (`chat.api`): `Spec`, `Borrow`, `open_chat`, `post`, `chats`, `read`, `last_n`, `attach`.
- From the tickets (`tickets.api`): `start_record`, `story_of`, `work`, `send_answer`, `INLINE`.
- From the top: `acts_of()`, the tickets' acts (`bin/ticketstart.py`'s `ACTS`) an answer goes through, and for `show` the chat part's
  acts (`bin/chatstart.py`'s `ACTS`).

## What it gives

| Hook point | What it does |
|---|---|
| none | it plugs into the chat part through its spec (`bin/chatuses.py`), and into the ticket's commands through `show` (`bin/ticketchatmirror.py`) |

`api.py` gives `make_spec(host, acts_of)`, `show(host, acts, state_dir, key, kind, text, who="session", **fields)` (a message in
the chat of the key's story; never raises: a failure goes to Errors, source Chat), `plan_text(state_dir, key)`, `routes(host)` and
`line_of(messages)`. The address: `GET /api/ticketchat?keys=A-1,B-2` -> `{"chats": {key: {id, on, line, waits, unread}}}` for each key with an
open Ticket chat; it opens nothing. A closed row's line (`summary.py`): the newest ask, plan or ticket-needed with nothing of
yours after it (waits), else the last message that is no status or working line, cut at 120 characters. `unread`
(`summary.unread`): the session said something, other than a status or working line, after the chat's `seen` mark (the blue dot on the Chat button).

## The files it owns

None of its own: its chats are the chat part's, `<state_dir>/chats/<id>/`, one per ticket (a chat of the Ticket spec with `{"key": story}`),
kept while the ticket is. A text longer than a message carries is kept as `attach/<n>.txt` there.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `spec.py` | the spec: the borrowed session, the words it is told, an answer sent as the card's |
| `mirror.py` | what the session's commands show in the chat, and the plan card's text |
| `summary.py` | the closed row's line |
| `addresses.py` | `GET /api/ticketchat` |
| `tests/` | its tests on the test kit: fake acts, seconds |
