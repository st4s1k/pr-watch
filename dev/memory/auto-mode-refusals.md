---
name: auto-mode-refusals
description: "Auto mode refuses some steps here; which ones + the way out of each is private: read that file before a push, delete, kill, release, settings change or Jira/GitHub write"
metadata:
  node_type: memory
  type: reference
---

List of what auto mode refuses + lets through here, each w/ its way out: `~/.pr-watch-dev/private/auto-mode-refusals.md`. Read it before a push, delete, kill, release, forced git step, settings change, Jira/GitHub write. A new refusal goes there, never here.
- A refusal ends the whole Bash call: write files w/ Write first, then the step that may be refused.
- Settings + permissions are the maintainer's to change: give them the exact `!` line.
- A screen item waits for the maintainer's yes. Yes on a picture a build redrew = they press it on the item's card on the devboard; never written in their name.
