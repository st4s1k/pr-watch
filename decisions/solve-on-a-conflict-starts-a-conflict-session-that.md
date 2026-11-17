---
name: solve-on-a-conflict-starts-a-conflict-session-that
date: 2026-10-13
section: how-we-build
state: in force
---

# Solve on a conflict starts a conflict session that rebases, solves and stages; PR Watch pushes

The message to it reads: "PR <n> conflicts
with main after <what merged>: rebase on main, fix the conflicts, run the tests, push with a lease". It carries the
files and the conflict pass's notes, once per (main, PR head) (bin/solveconflict.py). With no session of yours on the
ticket, the PR's Auto-fix goes on and PR Watch's own session starts at once. A handed change not done counts as work
that starts it. The row then says who is on it.
Was: Solve on a conflict hands it to the PR's session as a change, or to PR Watch's own.
Why: the maintainer, 2026-10-13: "I think your picks are reasonable" (Solve sends it to your session to rebase and
fix). The page grows 720 bytes (the button, the row's words): `dashboard_bytes` raised by that much.
Then (2026-10-17) Solve conflicts by itself (`solve_conflicts.on`, Settings › Automation, on by default). At each
check, Solve is pressed for each PR of yours in conflict with main, once per (main, PR head). That holds even after
its change is done (bin/minesteps.py). Auto-rebase's skip for a conflict with main then tells the session no rebase
line, as Solve's message says it (the gate in bin/rebasetell.py). A dirty checkout or a conflict under another PR is
still told.
Off: a conflict waits for your Solve. Why: the maintainer, 2026-10-13: "as soon as a ticket is assigned to me ...
fixed so the issues and comments it encounters until it waits for an approval, and then it merges on its own". The
page grows 920 bytes (the setting, its tour stop): `dashboard_bytes` raised by that much.
Then (2026-10-27), in state machine step 5 Solve hands nothing into a running session. It starts a conflict session
(`conflict-<ticket>-<repo>-<pr>`) that rebases, solves, stages and reports. PR Watch pushes. The maintainer: "A
conflict session replaces both".
Then (2026-10-28), state machine step 5 part 3 is built (bin/conflictsession/, skill pr-conflict). PR Watch rebases
the PR in its own worktree with `git rerere` on. A resolution seen before is replayed and pushed, with no session. Any
other starts the conflict session, which stages its files and runs `pr-watch-ctl.sh conflicts-solved`. PR Watch then
continues the rebase and pushes with a lease. `conflicts-call` gives it back as a call. A rebase skip for a conflict
with main is told to no session, the switch on or off (bin/rebasetell.py). `bin/solverebase.py` is gone.
Then (2026-10-29), state machine step 5 part 5 is built (bin/tickets/reminders.py). Each state that waits for you
(Plan ready, Stopped, Asks you, Not yours, Waits for GitHub, Your call, Held, Merge refused) reminds once. It does so
at a check, after `tickets.remind_hours` (4, Settings › Tickets). It sends one notification by the app's rule, and the
stay (its last move's time) is kept as `reminded` in its entry. A notice the rule held back comes at the next check. A
stay left sooner never reminds. No timer. The stamps are the clock. Part 2 is open. Stopped and Asks you show no
"reminded" on a card yet.
