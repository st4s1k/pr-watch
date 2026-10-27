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

## What we build toward

The maintainer (2026-10-27): "I want to make something beautiful, in usage, design, graphical and experiential,
structural, architectural, and I believe that simplicity, order and rules are the keys to that goal". Check every plan,
build, review and proposal against these; a change that breaks one says so and why.

1. **Simplicity.** The smallest thing that does the job; fewer files, fewer words, fewer controls.
2. **Order.** One owner per fact, file, state and control: no second copy, no second writer, no second word for one thing.
3. **Rules.** A settled choice is written once (DECISIONS.md) and followed; a new rule replaces the old, never sits beside it.
4. **Small pieces.** Each piece does one thing with a clear way in and out: a component, a plugin, a module.
5. **Honest state.** The screen, the board and the log never claim what is not true; when unsure, they say "unknown".
6. **Restraint.** A new feature must beat "make an existing one better"; finish before adding.
7. **Proof.** Say what a change cost and what it fixed, in numbers: usage %, time, parks, the maintainer's interventions.
8. **One voice.** Every screen speaks and looks the same: the writing-std skill, the design tokens.
9. **Undo.** Every action can be taken back; nothing destructive happens without the maintainer's press.
