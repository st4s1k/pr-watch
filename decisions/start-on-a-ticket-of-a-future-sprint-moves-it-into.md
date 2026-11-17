---
name: start-on-a-ticket-of-a-future-sprint-moves-it-into
date: 2026-10-23
section: how-we-build
state: in force
---

# Start on a ticket of a future sprint moves it into the active sprint; its card says when Plan would take it (2026-10-23).

Plan takes only To Do tickets of an active sprint (`bin/tickets/autoplan.py:75`); a To Do ticket of a
future sprint says so on its card: "Starts by itself when Sprint 22 begins, Oct 28." Your Start on such a ticket first
moves it into the active sprint of the same board. PR Watch's own code does it, as for the other Jira moves. It then
starts as before. A subtask's story is what moves (Jira keeps a subtask in its story's sprint). A failed move is one
line in Errors and is tried again at the next check; the start goes on. Why: the maintainer asked why API-4934 (Sprint
22, future) was not started, said "ok" to the card saying why, then: "when I hit Start I want sprint to change in
ticket to current". Replaced on 2026-11-10: the sprint is no longer moved (see "One Start on the story row").
