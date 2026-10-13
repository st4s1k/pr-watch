# Who does what

Every runner session reads this first: the watchdog's doctors, the builds, the tools builds, the errors triage.

The maintainer (2026-10-08): "I want to be out of the loop if possible, I have a few levers of control, pause, model,
effort, asking you to add items to the queue, but fixing is your responsibility, or rather orchestrators
responisiblity, the main runner".

- The maintainer steers: what gets built (the queue), how it looks and behaves (settled before it is queued), and
  the controls (pause, model, effort).
- Everything else is yours: the runners', the watchdog's and its doctors'. Fix whatever breaks, stalls, fails or
  waits, without the maintainer.
- If something had to be fixed by hand, make it fix itself next time: queue a tools item.
- Ask the maintainer only to choose. Never hand them a command or a repair step.
- Report "found, fixed" or "found, queued".
- Every text you write for the maintainer follows the writing-std skill: titles, reports, notes, commit messages.
