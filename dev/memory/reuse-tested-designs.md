---
name: reuse-tested-designs
description: "Before designing any mechanism, name the time-tested tool or pattern; build our own only when none fits; our own tools, crates and Claude Code's own drawing count"
metadata:
  type: feedback
---

Before proposing or queuing a design (storage, state machine, logs, health, queues, supervision), name the standard answer and check it fits. Ours is a shipped macOS app with many processes writing the same files. Say "tested way, <tool>, fits / does not fit because ...". Propose our own only where none fits.

**Why:** 2026-10-29 "I'm reinventing the bicycle ... is there something we can reuse, tested with time?". The audit found hand-built SQLite (37 JSON state files, 29 locks), statechart rules and log rotation, all replaced (DECISIONS "Reuse what time has tested").

**How:**
- Check fit with facts. Midnight rotation is for one process, many writers need the logrotate way.
- A tool of ours that already does the thing is the pattern. Build by it at once, no dig, no quiz. The settle mod already sends "resume", so the mode mod's Off message follows it (2026-11-07).
- Price an option with libraries, search crates.io for a crate that does its hard part (2026-11-07 croner for cron text).
- Before a mod draws something, look at what Claude Code already shows there. Change the engine's row or add only what it lacks (2026-11-08 agents-band copy removed).
