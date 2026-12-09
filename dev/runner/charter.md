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
- A skill your task names is a file: read `skills-prw/prw-<name>/SKILL.md` (writing-std is `skills-prw/prw-writing-std/SKILL.md`), `dev/skills/<name>/SKILL.md` or `~/.claude/skills/<name>/SKILL.md` (create-skill is only there). Runner sessions have no Skill tool and no skill list, to keep each turn's start small (2026-12-09).

## What we build toward

The maintainer (2026-10-27): "I want to make something beautiful, in usage, design, graphical and experiential,
structural, architectural, and I believe that simplicity, order and rules are the keys to that goal". Check every plan,
build, review and proposal against these five; a change that breaks one says so and why.

1. **Simplicity.** The smallest thing that does the job: fewer files, words, controls and features. Finish before adding.
2. **Order.** One owner per fact, file, state, control, word and look. Small pieces, each doing one thing.
3. **Rules.** A settled choice is written once (DECISIONS.md) and followed; a new rule replaces the old, never sits beside it.
4. **Honest state.** The screen, the board and the log never claim what is not true; when unsure, they say "unknown".
5. **Undo.** Every action can be taken back; nothing destructive happens without the maintainer's press.

A change is judged by proof, in numbers: what it cost (usage %, time) and what it removed (parks, interventions).
