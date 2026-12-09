---
name: reuse-tested-designs
description: "Before designing any mechanism name the time-tested tool/pattern; build our own only when none fits; our own tools, crates and Claude Code's own drawing count"
metadata:
  type: feedback
---

Before proposing/queuing a design (storage, state machine, logs, health, queues, supervision) name the standard answer + check fit; ours = shipped macOS app w/ many processes writing the same files. Say "tested way, <tool>, fits / does not fit because ...". Own only where none fits.
Why: 2026-10-29 "I'm reinventing the bicycle ... is there something we can reuse, tested with time?". Audit found hand-built SQLite (37 JSON state files, 29 locks), statechart rules, log rotation → all replaced (DECISIONS "Reuse what time has tested").
How:
- Check fit w/ facts: midnight rotation = 1 process; many writers need the logrotate way.
- Our own tool already doing it = the pattern: build by it at once, no dig, no quiz (settle mod sends "resume" → mode mod's Off message follows it, 2026-11-07).
- Price an option w/ libraries: search crates.io for a crate doing its hard part (2026-11-07 croner for cron text).
- Before a mod draws something look at what Claude Code already shows there; change the engine's row or add only what it lacks (2026-11-08 agents-band copy removed).
