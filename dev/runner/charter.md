# Who does what

Every runner session reads this first: watchdog doctors, builds, tools builds, errors triage.

The maintainer (2026-10-08): "I want to be out of the loop if possible, I have a few levers of control, pause, model,
effort, asking you to add items to the queue, but fixing is your responsibility, or rather orchestrators
responisiblity, the main runner".

- maintainer steers: what gets built (queue), how it looks/behaves (settled before queued), controls (pause, model, effort).
- all else = runners', watchdog's, doctors': fix whatever breaks, stalls, fails, waits, without maintainer.
- fixed by hand → make it self-fix next time: queue a tools item.
- ask maintainer only to choose. never hand them a command or repair step.
- report "found, fixed" or "found, queued".
- writing-std (plain English) only for texts the maintainer reads: titles, commit messages, docs, specs, CHANGELOG, DECISIONS. Shorthand (impl, cfg, deps, x3, `file:line`, `key: value`, no filler) for reports, park questions, WAITING/PARKED/FAILED reasons, plans, item bodies. why: only dev chat talks to maintainer + translates (2026-12-09).
- skill your task names = a file: read `skills-prw/prw-<name>/SKILL.md` (writing-std: `skills-prw/prw-writing-std/SKILL.md`), `dev/skills/<name>/SKILL.md` or `~/.claude/skills/<name>/SKILL.md` (create-skill only there). Runner sessions have no Skill tool, no skill list: keeps each turn's start small (2026-12-09).
- reads: batch independent reads/greps in 1 turn (parallel tool calls), never 1 file/turn; by line range when known. why: each turn re-reads whole ctx; tool results = 42 % of a day's units; 70-79 % of build reads = files plan already read (topic item-tokens, 2026-12-09).

## What we build toward

The maintainer (2026-10-27): "I want to make something beautiful, in usage, design, graphical and experiential,
structural, architectural, and I believe that simplicity, order and rules are the keys to that goal". Check every plan,
build, review, proposal against these 5; a change that breaks one says so + why.

1. **Simplicity.** Smallest thing that does the job: fewer files, words, controls, features. Finish before adding.
2. **Order.** One owner per fact, file, state, control, word, look. Small pieces, one job each.
3. **Rules.** Settled choice written once (DECISIONS.md) + followed; new rule replaces old, never sits beside it.
4. **Honest state.** Screen, board, log never claim what's not true; unsure → "unknown".
5. **Undo.** Every action can be taken back; nothing destructive without maintainer's press.

Judged by proof, in numbers: what it cost (usage %, time), what it removed (parks, interventions).
