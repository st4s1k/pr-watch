# chat

One chat part that any use of the app drives by a spec in code: the thread, its own Claude session, the reply box, the
idle end. A use gives only its `Spec` (`spec.py`), never a setting: its skill, its model row, what its session starts
with, the message kinds it may show, its words for them, its first message. The page side is `dashboard/ui/chat/`.
A use adds its spec to `bin/chatuses.py`'s `USES` (New ticket's, `bin/newticket/`; the Ticket chat's, `bin/ticketchat/`), which every process that runs a chat
imports (the watcher, the dashboard, a session's `pr-watch-ctl.sh chat`). Its page files load
with My tickets' parts (`dashboard/pages.py`, `LATER`) until another use needs them elsewhere.

## What it takes

- From the host (`core/host.py`): `clock()`, `config()` (the state folder), `held(config, kind, now)` (the
  `pass.start` point: a Usage tab limit holds the session, and the thread says which and when), `report(...)` for a
  start that broke.
- From core: `core.files` (every file written whole, under a lock), `core.clock`, `core.usagewait` (the limit's words).
- From the health part (`health.api`): `live(record)`, whether the chat's session runs (not the kept "started" alone).
- From the top, as `acts` (`register(host, acts)`, `routes(host, acts)`; the app's are `bin/chatstart.py`'s `ACTS`):
  `ctl()` the command's path, `launch(config, chat, prompt, tools)` -> the chat's `{session, tmux, model, effort}` (raises
  `Refused` with why), `tell(config, chat, text, once)` -> `(sent, why not)` (the message carries its mark `once`; sent is
  `None` for a send that may have arrived: tried again, then typed into the window, its session's log tells), `reachable(config, chat)`
  (a process of the session has a socket), `later(chat_id, work)` (delivery after the answer, in order), `ended(config, chat)` -> how its
  window ended, `close(config, chat, why)`, `live(state_dir, chat)` -> what it does now.

## What it gives

| Hook point | What it does |
|---|---|
| `check` | after each check: a chat held for usage tries its start again; one whose window ended, or idle 30 min, ends (its thread kept) |

The addresses (`routes(host, acts)`, `addresses.py`; the dashboard adds them, `dashboard/chatroutes.py`): `GET /api/chat`,
`POST /api/chat/open`, `send`, `stop`, `close`, `undo`, `seen` (`{"id", "n"}`: you have read up to message `n`; kept as `seen` in the chat's record, it only rises and never passes the last message; `GET /api/chat` gives it back as `seen`). The session's command: `pr-watch-ctl.sh chat <id> <kind>
"<text>" [--file <path>] [--old <a> --new <b> --undo <token>] [--source <label>=<link>]...` (`ctl.py`, run on the app's
host by `bin/chatctl.py`): a kind that is not a tool of that chat's spec is refused with exit 2, and a Claude Code
session (its `CLAUDE_CODE_SESSION_ID`) posts only to its own chat.

`api.py` also gives `Spec`, `Borrow`, `refresh`, `add_spec`, `spec_of`, `tools_of`, `ctl_words_of`, `open_chat`, `send`, `close`, `undo`, `see`,
`run_ctl`, and `post(host, chat_id, kind, text, who="session", **fields)`: a message in the thread for a use's own command
(its ctl words), as the session or as the app. A spec's `clean(text)` -> `(text, what it cut)` runs on every text of yours, and on each attached file that reads as
UTF-8 text, before the thread or the session has it (a picture stays as it is); one status line says what was cut ("Cut from what the session reads: …").

## A borrowed session

A spec with `borrow` (`Spec.borrow`, a `Borrow(session, told, deliver)`) has no session of its own: its chat borrows one
that runs anyway, the Ticket chat's (`bin/ticketchat/`) the ticket's PR Watch session. `session(config, args)` gives
`{session, tmux, name, where, model, effort}` of the one to borrow, or None; the chat looks for it again at every message,
every check and every command of its session (`refresh()`), so a Resume's new session id is followed. None: the chat is
held, *"No session runs for this ticket."* said once, and a send stays unsent. `deliver(config, chat, text)` may send your text
itself, `(sent, why)`, and None lets `told(config, chat, text, ctl)` go through the messenger in the use's words. The chat
never launches, stops or closes it: Stop and close are refused (409), it has no idle end, and `public()` says `borrowed`.

## The tools of a chat

Every chat has `say`, `ask`, `changed` and `working`; a spec adds its own kinds (`Spec.tools`), each a card on the page
with the buttons the spec lists (`Spec.buttons`). Its session may run only the words of its spec (`ctl_words_of`:
`chat` and the spec's own), in the permission list `bin/chatstart.py` fixes at its launch and in its guard's limits.
It writes only in its chat's folder and never to Jira. Its list has no Grep or Glob (this Claude Code has neither) and no free
Bash: New ticket reads code, tickets, PRs and checks with the words of `bin/chatreads/` (`code`, `board`, `prs`, `pr-checks`,
and `refs`), each named in its spec's `ctl_words`. The Ticket chat borrows the ticket's session, which runs every word.

## The files it owns

`<state_dir>/chats/<id>/`: `chat.json` (the record: spec, args, session, window, state `started` or `held` or `ended`,
the time of the last message), `thread.jsonl` (one message a line: `n`, `at`, `who` you, session or app, `kind`, `text`,
`fields`), `attach/<n>.<ext>` (what you attached to message `n`; the session reads each by its path). A chat of one
spec and args is open once (`open_chat` gives the one open). A `working` line replaces the one before it. A session that ends is not resumed: the next one starts with the thread so
far in its prompt, so what you wrote while it was away is in it.

## Its parts

| File | Job |
|---|---|
| `api.py` | `register(host, acts)`, and the names others may use |
| `spec.py` | `Spec`, `Borrow`, the specs by name, the base tools and the words of each |
| `thread.py` | the chat's files: record, messages, attachments |
| `session.py` | the session's start (the usage hold), a borrowed session's look-up, what you send, the idle end, Undo |
| `ctl.py` | `pr-watch-ctl.sh chat`: a message into the thread, only the spec's kinds |
| `addresses.py` | the dashboard's addresses |
| `tests/` | its tests on the test kit (`tests/kit.py`): a made-up spec and a fake `acts`, seconds |
