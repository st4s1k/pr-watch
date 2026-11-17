---
name: the-state-machines-get-typed-edges-first-then-a-pr
date: 2026-11-07
section: how-we-build
state: in force
---

# The state machines get typed edges first, then a PR type and a ticket type (2026-11-07).

First the edges. Each
machine's messages become enums, its door is the only way to write a state, and a test ties every row to a sender.
Then a `Pr` and a `Ticket` type hold their data and state, with their actions as methods. Two traits are shared, the
machine and the job. There is no trait per action, since a trait with one user is extra code. A rule such as "no plan
session while someone is on the ticket" sits on the state it guards. The door checks it on every move in and parks a
move that fails it. Typestate and state machine crates are out. The state lives in SQLite and comes back as text, and
the table plus the door is the tested pattern here. Why: the misses came from the edges. A row had no sender, and
Fixing sat over an hour. A sender had no guard, twice, on 11-03 and 11-05. The maintainer, 2026-11-07 23:35, "B then
C, A" (topic structs-and-traits). Built 2026-11-09: `Call::send` is the one way in, and a state keeps its rule in
`TableDef::rule`. A check that keeps a ticket or a PR out of a state goes there, never on one sender.
Then (2026-11-09 15:41) the maintainer picked "Yes, enum + links() (Recommended)". The state is an enum whose
`links(self)` is an exhaustive match, held in a `Machine` struct, and the door's table is built from it. `Machine` is
a struct, not a trait, and the four text tables (`item`, `question`, `sessions`, `pass`) get typed events. See "The
code is one tree of types under `App`; each job has one owner".
Then (2026-11-12 11:39): one function says a key is late, on the awake clock. The check and Health's Late rule both
call it. Health's own skip for In review, its own Auto-fix rule and its wall clock go. So does the second copy of
Finishing's 2 hours. A session's Starting and Idle count awake time too, since they call the table's `overdue`. The
awake clock stays in the memory of `prw serve`, so a `prw health` typed in a terminal knows no sleep. Why: Health and
the check could disagree about one key. After the Mac slept, Health counted the sleep and the check did not. The
maintainer, 11:39: "workflow-duplications - your picks", on [workflow-duplications-2]. Built by part 2 of
`state-limits-watch` (topic workflow-duplications).
Then (2026-11-12 11:39): Held is a wait with the reason "you set it aside", and it never reminds. The page says one
word for it, Quiet. The button says "Move to Quiet" and the card says "Quiet by you". The state's id stays `held`. The
7 Hold rows that no press can send go. Why: the only way into Held is Move to Quiet on a teammate's PR, and such a PR
is In review or Waits for GitHub. So the rows from the 7 states of your own PR were dead. No real PR could show Held's
reminder, and the test for it could not pass. The maintainer, 11:39: "workflow-duplications - your picks", on
[workflow-duplications-4], where the pick was the word Quiet. Built by part 1 of `state-limits-watch` (topic
workflow-duplications).
