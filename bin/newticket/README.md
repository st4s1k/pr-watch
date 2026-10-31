# newticket

A chat on My tickets drafts a Jira ticket from what you paste, and PR Watch's server creates it (or changes a ticket that
exists) only when you press. The chat is the chat part (`bin/chat/`) with this feature's spec; the session behind it
follows the `write-ticket` skill and builds the draft with `pr-watch-ctl.sh ticket-draft`. It never writes to Jira:
the guard refuses `jira-create.py` and `jira-description.py` to it. The page side is `dashboard/ui/newticket/`.

## What it takes

- From the host (`core/host.py`): `config()` (the state folder, `jira_site`, `jira_team`, the repos), `clock()`,
  `jira` (`login`, `call`: `core/jira.py`, `core/fakes.py`'s Jira in tests) and `report(...)` for a Jira that refused.
- From the chat part (`chat.api`): `Spec`, `post(...)` (a line in the thread), `get`, `close`.
- From errors (`errors.api`): `redact`, the secret rules the paste is cut with.
- From the jira-ticket skill (`skills/jira-ticket/`, loaded by `adf.py`, never copied): `to_adf`, `unwrap`,
  `copy_fields`, `create_value`.
- From the top, as `show` (`neededctl.main(state_dir, argv, show)`): `bin/ticketchatmirror.py`'s, which puts the ask in the
  ticket's chat too.
- From the top, as `acts` (`routes(host, acts, after)`): what ends a chat's session (`bin/chatstart.py`'s `ACTS`), and
  `after(config, ask)`, called once when a ticket is created for a ticket's session's ask (`bin/neededtell.py`'s `due`).

## What it gives

| Hook point | What it does |
|---|---|
| none | it plugs into the chat part through its spec (`bin/chatuses.py`), not through a hook point |

`api.py` gives `SPEC` (the chat's spec), `routes(host, acts, after=None)`, `run_ctl` and `created(state_dir)` (the keys of the tickets
it made, kept by `bin/tickets/newkeys.py`; My tickets' flow never plans one by itself).

The session reads with the words of `bin/chatreads/` (`board`, `prs`, `pr-checks`, `code`, `refs`), named in its spec's
`ctl_words`; the guard allows only those and `ticket-draft`, `chat`.

The session's command, `pr-watch-ctl.sh ticket-draft <chat> …` (`ctl.py`, run on the app's host by
`bin/ticketdraftctl.py`; the session check is the chat command's):

- `set <field>=<value>...` one Changed line per call, with Undo. Fields: `type`, `project`, `parent`, `summary`, `assignee`,
  `sprint`, `labels`, `priority`, `like`, `looks-like`, `customfield_<n>`, `link=<kind> <KEY>`, `unlink=<KEY>`. A value Jira
  knows by an id is `<id> (<words>)`; the words show, the id is sent.
- `body "<markdown>"` the markdown body, whole, in one quoted argument (a session's permission list allows one plain
  command: no heredoc, pipe or `$(...)`). Claude Code refuses a quoted newline before `#`, so a session writes the
  body on one line with each line break as `\n`; one line that is a file works too. It is read through `clean.py` (a secret is
  cut, and the chat says so).
- `edit <KEY>` change that ticket: its summary and description as read, for a before and after.
- `needs` the fields Jira requires that nothing fills, with their allowed values.
- `show` the draft card, "Draft N · Task · "summary" · K criteria", with the one button, Create in Jira….

Exit 2 for an unknown field, bad words, a chat that is not New ticket's, or another session.

The dashboard's addresses (`addresses.py`; `dashboard/newticketroutes.py` adds them): `GET /api/newticket/draft?chat=`
(the preview), `POST /api/newticket/create {chat, anyway, version}`, `POST /api/newticket/update {chat, version}`. A press names the
version of the draft it saw; a draft that changed since gets a 409 and the preview again.

A ticket's session says a ticket is needed with `pr-watch-ctl.sh ticket-needed <KEY> --what "<line>" --why "<line>"`
(`bin/newticket/neededctl.py`, run by `bin/ticketdraftctl.py needed`; the fix and ticket sessions run it). When the work goes into a PR of the session's own ticket
instead, `ticket-needed-done <KEY> <id> --why "<line>"` closes the ask (state "withdrawn", its why and who in the action log); it leaves
My tickets, and an ask of another story is refused. `needed.py` keeps the ask; three more addresses:
`GET /api/newticket/needed` (the asks with their words), `POST /api/newticket/needed/open {id, how}` (`how` "open" drafts
at once, "chat" talks first; the chat's args hold only the ask's id, so a second press reaches the same chat, seeded as a
subtask of the story assigned to you) and `POST /api/newticket/needed/dismiss {id}`. A created ticket calls `after` (`bin/neededtell.py`'s, on a thread of its own), which tells the asking session its key; its
line stays on My tickets until you hide it (`dismiss` on a created ask).

## The press

The session cannot press: its permission list has no shell but PR Watch's own command, so it cannot call these addresses
or Jira.

`create.py`. Create reads the project's create screen, copies from the `like` ticket every field the screen has that it
set (not assignee, sprint, rank, estimates), puts the draft's own values over them and sends the ticket, then its links.
It stops with a 409 and its words when a ticket may be the same (`looks-like`, until you press "Create anyway"), when
Jira requires a field nothing fills ("ask in the chat"), or when Jira refuses or fails (the draft stays; Errors gets the
status and the key, never the text; a Jira that says what it found wrong, a 4xx, says it in the chat's words and is not an
error record). One press at a time (a lock), so two presses make one ticket. Done, the chat says "<KEY> created", `created.json` keeps the key, the draft is
dropped and the chat ends. An edit reads the ticket again first: one changed since it was read is shown again with its
new before, and nothing is written.

## The files it owns

`<state_dir>/newticket/<chat>.json` (the draft: version, mode, fields, shown words, body, before, plan, history for
Undo), `<state_dir>/newticket/created.json` (`{"keys": [...]}`), `<state_dir>/newticket/needed.json` (the asks of a ticket's
session: key, story, what, why, notes, count, state, chat, created, told).

## Its parts

| File | Job |
|---|---|
| `api.py` | `SPEC`, `routes`, `run_ctl`, `created` |
| `spec.py` | the chat's spec: skill, words for the session, button, Undo |
| `draft.py` | the draft's file and its changes, undone by version |
| `ctl.py` | `pr-watch-ctl.sh ticket-draft` |
| `needed.py` | the asks of a ticket's session for a ticket, and the draft seeded from one |
| `jiraplan.py` | the create screen, what is copied, what is missing |
| `create.py` | Create and Update, on a press |
| `addresses.py` | the dashboard's addresses and the preview |
| `adf.py` | markdown to Jira's format and back, with the skill's own scripts |
| `clean.py` | secrets cut from a paste |
| `tests/` | its tests on the test kit with a fake Jira: no real write |
