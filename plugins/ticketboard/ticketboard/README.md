# Ticket board

A Claude Code pane for one Jira story: its subtasks, the steps of each, the acceptance criteria, what is next and what
waits. It only reads: your `WORK.md`, git, `gh` and Jira. Installed from PR Watch's Settings › Claude Code, the Ticket board row (a Claude Code
plugin; off removes it; setup has no Extras step), it works with the ticket-workflow skill.

## 1. Open it

*Open the board with `/ticketboard` in a Claude Code session, or let ticket-workflow open it.*

`/ticketboard` shows the story of the branch your session's folder is on. `/ticketboard KEY` shows another story. The
ticket-workflow skill calls the board's tool when work on a ticket starts or resumes. A narrow terminal does not show
the pane: type `/ticketboard`.

## 2. Pick a story

*The Stories view lists a row for each story that has a branch or an export on this Mac.*

Press `s` for the Stories view: one row per story, its branches under it, its title and Jira status. A story with no
branch yet says "no branch yet". Closed stories fold into one line. The pick holds for that session until you pick
again or press `c`.

## 3. Read WORK.md

*The board draws the story from `WORK.md` and the story folder, in the shape ticket-workflow writes.*

- `## In progress` names the active subtasks; one `### <KEY>` block per subtask sits under `## Todo`.
- The `## Acceptance` table gives each acceptance criterion its test and its state: met, tested, failing, untested.
- Blockers sit in their own section; the board shows what a subtask waits on.
- Nothing is written to GitHub, Jira or your repos.

## 4. Start

*Start runs ticket-workflow on one story, after you confirm in the pane.*

A Stories row with no branch yet, or a typed key, offers Start. After you confirm, the board runs
`/ticket-workflow start KEY` in your session. The board never starts the skill by itself, so the two never call each
other in a loop.

## 5. Pause

*The board never stops asking; it asks less when nothing changes, and starts again at once when something does.*

Jira and GitHub are asked 30 s after a change, then every 1, 2, 4 and 8 minutes while nothing is new, then every 15 minutes
for good. The URL checks in WORK.md start at 2 minutes, then 4, 8, and every 15 minutes. A change found by any of them (a
Jira or GitHub change, or a URL that answers another code), any press on the pane, opening it, or Resume takes all three
back to their lowest: 30 s, and 2 minutes for the URLs. Nothing stops by itself, so a quiet weekend costs about four
Jira reads an hour. The Pause button in the story card's head (or `p`) stops every read by hand, and the pane head and
the status line say "Paused by you at HH:MM". Resume (or `p`) reads once at once and starts again at the lowest waits.
The pause belongs to the session's own board and survives a reload. Opening the pane while paused reads once to show fresh
data, then stays paused.

A session where the board was never opened shows no status line and makes no timed reads. The board counts as opened
once the pane is shown (`/ticketboard`, the open tool) or a story is kept as the session's pick.
