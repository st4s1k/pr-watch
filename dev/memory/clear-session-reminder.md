---
name: clear-session-reminder
description: when this session's transcript passes 15 MB, save progress first, then suggest /clear; a hook says when
metadata:
  type: feedback
---

When a pr-watch session grows big, suggest /clear, but always save progress first: what is in flight and what waits for the maintainer into `dev/notes/resume-here.md`, replacing its one "# Now" block (never append; the file holds only that block), WORK.md's In progress when no build runs, and memory for anything settled. Then one line suggesting /clear and where the notes are.

**Why:** the maintainer (2026-10-04): "remind me to clear the chat ... from time to time, have a limit of some kind when you start suggesting to clear the session, but before suggesting always save progress somewhere, so that info isn't lost". Long sessions reread their whole transcript at every reply (this one reached 23 MB).

**How to apply:** the UserPromptSubmit hook `dev/run-queue.sh session-size-reminder` (in this repo's `.claude/settings.local.json`) adds the reminder at 15 MB, then every 5 MB more. Act on it in that reply. See [[usage-conservative]].

After /clear the SessionStart hook `dev/run-queue.sh resume-after-clear` (matcher "clear", pr-watch-dev only) sends "resume" and hands over that block: the maintainer types only /clear (2026-10-20, "I see a repetitive pattern, with /clear -> resume"). Session crons survive /clear; do not redo their checks on resume.
