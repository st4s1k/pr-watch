---
name: reuse-tested-designs
description: "Before designing any mechanism for pr-watch, name the time-tested tool or pattern for it first; propose building our own only when none fits"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 8765c77a-4cce-43dc-ab6a-ea2ba801c010
  modified: 2026-10-28T22:21:51.292Z
---

Before proposing or queuing a design (storage, state machine, logs, health, queues, supervision), first name the
standard, time-tested answer and check whether it fits the app (Python standard library only, a shipped macOS app,
many processes writing the same files). Propose our own only where none fits, and say why.

**Why:** the maintainer, 2026-10-29: "seems like I'm reinventing the bycicle architecture/design-wise cause I didn't
pull it out of my ass, I've seen these kinds of approaches ... is there something we can reuse, that is tested with
time ... this is not something extremely unusual we are developing afterall". That night's audit found hand-built
versions of SQLite (37 JSON state files, 29 locks), statechart rules (a queue of past facts that lost API-4664's
"done"), and log rotation (a custom daily tar); all three were replaced the same night (DECISIONS "Reuse what time
has tested", 2026-10-29).

**How to apply:** in every proposal, one line "tested way: <tool or pattern>, fits / does not fit because ...".
Check the fit with facts: e.g. Python's midnight log rotation is for one process only, so many writers need the
logrotate way. Never lean on GitHub repo settings: see [[github-settings-out-of-reach]].

Our own tools count too. On 2026-11-07 at 12:07 the maintainer asked whether the mode mod should send the chat a
message on Off. I wrote a topic file and was about to weigh options. The settle mod already sends "resume" the same
way, and the maintainer said "you already know how to send commands and messages from the mod". When a tool of ours
already does the thing, I build at once by its pattern. I say so in one line, with no dig and no quiz.

Libraries count when I price an option. On 2026-11-07 the job-schedule quiz called cron text the costliest choice. It
said cron needs a parser, a check of each line, UTC rules and error states. The maintainer picked it and asked whether
a cron-to-text library exists. The croner crate does all of that, so cron cost about the same as my pick. Before an
option's cost goes into a quiz, I search crates.io for a crate that does its hard part.

Claude Code's own drawing counts as a tested design. On 2026-11-08 at 02:39 the agents-band mod was removed. It drew a copy of the engine's agent list above the prompt, in worse words. The maintainer said, "I wanted an improved version of claude code's own list, not a copy of it above the input". Before a mod draws something, look at what the engine already shows in that place. Change the engine's row, or add only what it lacks.
